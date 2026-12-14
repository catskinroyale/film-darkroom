//! The Develop panel's sections: Film, Light, Grain and Print, with advanced controls
//! in expandable rows. Every control carries a one- or two-line hover explanation of
//! what it does and how it changes the image.

use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Vec2};
use fd_profiles::colour::{FilmKind, GrainSpec, ModelSummary, Style};

use crate::widgets::{self, Segment, SliderSpec, inset};

mod help {
    pub const FILM: &str = "The film stock. It sets colour rendering, contrast, latitude, grain and halation.\nNegative films are printed or scanned (see Print); slide films are viewed directly.";
    pub const FORMAT: &str = "Film size. A larger negative is enlarged less for the same print, so its grain looks finer\nand its halation tighter.";
    pub const CROP: &str =
        "Use only the centre of the frame. Cropping means enlarging the film more, so grain grows.";
    pub const PUSH: &str = "Develop longer (push) or shorter (pull). Your photo's exposure is kept:\na push adds contrast, saturation and grain; a pull softens. Slides get lighter when pushed.";
    pub const EV: &str = "Under- or over-exposes the film in stops. The lab still prints mid-grey as mid-grey, so for\nnegatives this changes character, not brightness: +1 is the classic richer, cleaner overexposed\nnegative; −2 is thin, muddy and grainy. Slides simply get lighter or darker.";
    pub const INTERLAYER: &str = "Strength of the film's interlayer (DIR coupler) effects: how much each colour layer\nholds back the others. More gives purer, more saturated colour; neutrals never change.";
    pub const CURVES: &str = "Net density of each dye layer against log exposure (0 = the metered mid-grey).\nRed, green and blue lines are the cyan, magenta and yellow dye layers.";
    pub const HALATION: &str = "Light reflected from the film base back into the emulsion: a red-orange glow round\nbright lights. ×1 is the film's own (faint with an anti-halation backing, strong without).";
    pub const HALATION_SIZE: &str = "Spread of the halation glow, relative to the film's own.";
    pub const BLOOM: &str =
        "A soft glow over highlights, like a diffusion filter or an old uncoated lens.\n0 is off.";
    pub const BLOOM_SIZE: &str = "How far the bloom spreads, as a share of the frame width.";
    pub const VIGNETTE: &str = "Lens fall-off: exposure lost in the frame's corners, in stops.";
    pub const NEW_PATTERN: &str = "Same grain amount and character, a different random pattern.";
    pub const GRAIN_SIZE: &str = "Coarseness of the dye clouds, relative to the film's own. Strength stays the same.\n×1 is the film's grain.";
    pub const GRAIN_AMOUNT: &str =
        "Strength of the grain, relative to the film's own. ×1 is the film's grain; 0 removes it.";
    pub const GRAIN_ROUGHNESS: &str = "Character of the grain: below 0 softer and smoother; above 0 grittier, with more\nisolated specks. 0 is the film's grain.";
    pub const RANDOMISE: &str =
        "A new random pattern with random size, amount and roughness, within a usable range.";
    pub const FILM_GRAIN: &str = "Back to the film's own grain: size ×1, amount ×1, roughness 0.";
    pub const GRAIN_READOUT: &str = "Diffuse RMS granularity at this enlargement (the same scale as black and white).\nAround 10 looks smooth; above 25 looks gritty.";
    pub const PRINT: &str = "How the negative becomes a positive: scanned with ideal dyes, printed on colour paper,\nor printed on cinema print film. Each has its own contrast, blacks and dye colours.";
    pub const PRINT_EXPOSURE: &str = "Printer exposure relative to the lab's timing (mid-grey prints as mid-grey).\nMore exposure makes the print darker; less makes it lighter.";
    pub const RED: &str = "Printer points of red: positive takes red light out of the printer, so the print gets redder;\nnegative gives cyan. One point is about 1/12 stop.";
    pub const GREEN: &str =
        "Printer points of green: positive makes the print greener; negative gives magenta.";
    pub const BLUE: &str =
        "Printer points of blue: positive makes the print bluer; negative gives yellow.";
    pub const STOCK_LOOK: &str = "Apply the lab rendering this film is known for (for example Gold's warmth, 400H's mint green),\non top of grey timing. Off: strictly neutral greys.";
    pub const SLIDE_COLOUR: &str = "Slide film has no print: these act as colour-compensating filters on the camera.\nPositive adds that colour.";
    pub const PROJECTION: &str = "Slide brightness on the light box: more makes the slide darker.";
}

/// Display order and short names for films.
fn films() -> Vec<(&'static str, &'static str, &'static str, FilmKind)> {
    fd_profiles::colour::film_stocks()
        .into_iter()
        .map(|s| (s.id, s.name, s.about, s.kind))
        .collect()
}

const FORMATS: [(&str, f64, &str); 5] = [
    (
        "35 mm",
        36.0,
        "36 × 24 mm frame: the most grain for a given print size.",
    ),
    (
        "6×6 / 645",
        56.0,
        "56 mm wide medium-format frame (6×6 or 645): about 1.6× less enlargement than 35 mm.",
    ),
    (
        "6×7",
        70.0,
        "70 × 56 mm medium-format frame: about 2× less enlargement than 35 mm.",
    ),
    (
        "4×5",
        120.0,
        "4 × 5 inch sheet film: almost grainless at normal print sizes.",
    ),
    ("8×10", 203.0, "8 × 10 inch sheet film: no visible grain."),
];

const PUSHES: [(&str, f64); 6] = [
    ("Pull 2", -2.0),
    ("Pull 1", -1.0),
    ("Box", 0.0),
    ("Push 1", 1.0),
    ("Push 2", 2.0),
    ("Push 3", 3.0),
];

/// Random grain within a usable range, and a new pattern.
fn randomise_grain(s: &mut Style) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let mut state = nanos ^ s.seed.rotate_left(17);
    // SplitMix64: plenty for picking slider values.
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let mut unit = || (next() >> 11) as f64 / (1u64 << 53) as f64;
    let round2 = |v: f64| (v * 100.0).round() / 100.0;
    s.grain = GrainSpec {
        size: round2(0.7 * (2.2f64 / 0.7).powf(unit())),
        amount: round2(0.6 + 1.4 * unit()),
        roughness: round2(-0.6 + 1.4 * unit()),
    };
    s.seed = next() % 100_000;
}

/// Section and expandable-row keys, in panel order (for "Edit…", which opens them all).
pub const SECTION_KEYS: [&str; 6] = ["film", "compression", "light", "grain", "print", "image"];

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

/// Film: stock, format, enlargement and processing; details and curves in flyouts.
pub fn film_section(ui: &mut egui::Ui, s: &mut Style, summary: Option<&ModelSummary>, info: bool) {
    if info {
        film_info(ui, s, summary);
    }
    let films = films();
    let current = fd_profiles::colour::film_label(&s.film);
    let mut chosen = None;
    widgets::dropdown(ui, "film", "Film", &current, help::FILM, |ui| {
        let mut last_kind = None;
        for (id, label, about, kind) in &films {
            if last_kind.is_some_and(|k| k != *kind) {
                ui.separator();
            }
            last_kind = Some(*kind);
            if ui
                .add(egui::Button::selectable(s.film == *id, *label))
                .on_hover_text(*about)
                .clicked()
            {
                chosen = Some(*id);
            }
        }
    });
    if let Some(id) = chosen {
        s.film = id.to_string();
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
    if let Some(i) = widgets::choice(ui, &formats, 3) {
        s.format_mm = FORMATS[i].1;
    }
    widgets::slider(
        ui,
        &spec(
            "film.enlarge",
            "Enlarge",
            help::CROP,
            (1.0, 4.0, 1.0, 0.1),
            1,
            "×",
        ),
        &mut s.crop,
        true,
    );

    widgets::subtitle(ui, "Push / pull", help::PUSH);
    let segments: Vec<Segment> = PUSHES
        .iter()
        .map(|(label, stops)| Segment {
            label,
            selected: (s.push - stops).abs() < 0.17,
            enabled: true,
            help: help::PUSH,
        })
        .collect();
    if let Some(i) = widgets::choice(ui, &segments, 3) {
        s.push = PUSHES[i].1;
    }
    let ev = SliderSpec {
        signed: true,
        ..spec(
            "film.ev",
            "Exposure",
            help::EV,
            (-3.0, 3.0, 0.0, 1.0 / 3.0),
            2,
            " EV",
        )
    };
    widgets::slider(ui, &ev, &mut s.ev_compensation, true);
    ui.add_space(4.0);

    widgets::subsection(
        ui,
        "Colour layers",
        "Interlayer effect: how strongly the dye layers hold each other back",
        |ui| {
            let interlayer = spec(
                "film.interlayer",
                "Interlayer",
                help::INTERLAYER,
                (0.0, 2.5, 1.0, 0.05),
                2,
                "×",
            );
            widgets::controls(ui, &mut [(&interlayer, &mut s.interlayer, true)], 1);
        },
    );
    widgets::subsection(ui, "Characteristic curves", help::CURVES, |ui| {
        inset(ui, |ui| model_panel(ui, summary))
    });
}

/// Light: halation, bloom and vignette.
pub fn light_section(ui: &mut egui::Ui, s: &mut Style, info: bool) {
    let l = &mut s.light;
    if info {
        widgets::info_pane(ui, |ui| {
            let halation = if l.halation > 0.0 {
                format!("{:.2}× · size {:.2}×", l.halation, l.halation_size)
            } else {
                "Off".into()
            };
            widgets::info_row(ui, "Halation", halation);
            let bloom = if l.bloom > 0.0 {
                format!(
                    "{:.0}% · size {:.1}%",
                    l.bloom * 100.0,
                    l.bloom_size * 100.0
                )
            } else {
                "Off".into()
            };
            widgets::info_row(ui, "Bloom", bloom);
            let vignette = if l.vignette > 0.0 {
                format!("{:.2} stops", l.vignette)
            } else {
                "None".into()
            };
            widgets::info_row(ui, "Vignette", vignette);
            widgets::info_text(ui, help::HALATION.replace('\n', " "));
        });
    }
    let halation = spec(
        "light.halation",
        "Halation",
        help::HALATION,
        (0.0, 4.0, 1.0, 0.05),
        2,
        "×",
    );
    let halation_size = SliderSpec {
        log: true,
        ..spec(
            "light.halation_size",
            "Halation size",
            help::HALATION_SIZE,
            (0.25, 4.0, 1.0, 0.01),
            2,
            "×",
        )
    };
    let bloom_spec = spec(
        "light.bloom",
        "Bloom",
        help::BLOOM,
        (0.0, 60.0, 0.0, 1.0),
        0,
        "%",
    );
    let bloom_size_spec = SliderSpec {
        log: true,
        ..spec(
            "light.bloom_size",
            "Bloom size",
            help::BLOOM_SIZE,
            (0.3, 10.0, 2.0, 0.1),
            1,
            "%",
        )
    };
    let vignette = spec(
        "light.vignette",
        "Vignette",
        help::VIGNETTE,
        (0.0, 2.0, 0.0, 0.05),
        2,
        " stops",
    );
    // Bloom is a fraction in the style and a percentage on screen.
    let (mut bloom, mut bloom_size) = (l.bloom * 100.0, l.bloom_size * 100.0);
    let (bloom_before, bloom_size_before) = (bloom, bloom_size);
    let (halation_on, bloom_on) = (l.halation > 0.0, l.bloom > 0.0);
    widgets::controls(
        ui,
        &mut [
            (&halation, &mut l.halation, true),
            (&halation_size, &mut l.halation_size, halation_on),
            (&bloom_spec, &mut bloom, true),
            (&bloom_size_spec, &mut bloom_size, bloom_on),
            (&vignette, &mut l.vignette, true),
        ],
        5,
    );
    if bloom != bloom_before {
        l.bloom = bloom / 100.0;
    }
    if bloom_size != bloom_size_before {
        l.bloom_size = bloom_size / 100.0;
    }
}

/// Grain: size, amount and roughness relative to the film's own grain.
pub fn grain_section(ui: &mut egui::Ui, s: &mut Style, summary: Option<&ModelSummary>, info: bool) {
    if info {
        widgets::info_pane(ui, |ui| {
            if let Some(m) = summary {
                widgets::info_row(
                    ui,
                    "At print",
                    format!("{} ({:.0})", m.grain.describe(), m.grain.at_print),
                );
            }
            let source = if s.grain.is_film_grain() {
                "The film's own grain".to_string()
            } else {
                format!(
                    "Adjusted: size {:.2}×, amount {:.2}×, roughness {:+.0}",
                    s.grain.size,
                    s.grain.amount,
                    s.grain.roughness * 100.0
                )
            };
            widgets::info_row(ui, "Grain", source);
            widgets::info_row(ui, "Pattern", format!("No. {}", s.seed));
            widgets::info_text(ui, help::GRAIN_READOUT.replace('\n', " "));
            widgets::info_text(ui, "Press D and click the image to judge grain at 1:1.");
        });
    }
    let size = SliderSpec {
        log: true,
        ..spec(
            "grain.size",
            "Size",
            help::GRAIN_SIZE,
            (0.5, 3.0, 1.0, 0.01),
            2,
            "×",
        )
    };
    let amount = spec(
        "grain.amount",
        "Amount",
        help::GRAIN_AMOUNT,
        (0.0, 3.0, 1.0, 0.01),
        2,
        "×",
    );
    let mut rough = s.grain.roughness * 100.0;
    let roughness = SliderSpec {
        signed: true,
        ..spec(
            "grain.roughness",
            "Roughness",
            help::GRAIN_ROUGHNESS,
            (-100.0, 100.0, 0.0, 1.0),
            0,
            "",
        )
    };
    let rough_before = rough;
    if widgets::dials(ui.ctx()) {
        // The three dials at the left; the switch and push buttons in a column at the right.
        inset(ui, |ui| {
            let side = 104.0;
            let dials_w = ui.available_width() - side - 8.0;
            ui.horizontal_top(|ui| {
                ui.allocate_ui(egui::vec2(dials_w, 0.0), |ui| {
                    widgets::dial_columns(
                        ui,
                        &mut [
                            (&size, &mut s.grain.size, true),
                            (&amount, &mut s.grain.amount, true),
                            (&roughness, &mut rough, true),
                        ],
                    );
                });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    grain_buttons_column(ui, s, side);
                });
            });
        });
    } else {
        widgets::controls(
            ui,
            &mut [
                (&size, &mut s.grain.size, true),
                (&amount, &mut s.grain.amount, true),
                (&roughness, &mut rough, true),
            ],
            3,
        );
        inset(ui, |ui| {
            ui.horizontal(|ui| {
                if widgets::text_button(ui, "Film's grain", false, !s.grain.is_film_grain())
                    .on_hover_text(help::FILM_GRAIN)
                    .clicked()
                {
                    s.grain = GrainSpec::default();
                }
                if widgets::text_button(ui, "Randomise", false, true)
                    .on_hover_text(help::RANDOMISE)
                    .clicked()
                {
                    randomise_grain(s);
                }
                if widgets::text_button(ui, "New pattern", false, true)
                    .on_hover_text(help::NEW_PATTERN)
                    .clicked()
                {
                    s.seed = s.seed.wrapping_add(1);
                }
            });
        });
    }
    if rough != rough_before {
        s.grain.roughness = rough / 100.0;
    }
}

/// With dials: Film's grain as an on/off switch, then Randomise and New pattern as neon
/// push buttons. Switching the film's grain on remembers your own grain; switching it off
/// brings that back.
fn grain_buttons_column(ui: &mut egui::Ui, s: &mut Style, w: f32) {
    let kept_id = egui::Id::unique("fd-own-grain");
    let kept: Option<GrainSpec> = ui.data(|d| d.get_temp(kept_id));
    let film = s.grain.is_film_grain();
    let help = if film {
        "On: the film's own grain. Switch off to go back to your own grain settings."
    } else {
        help::FILM_GRAIN
    };
    if widgets::neon_switch(ui, "Film's grain", film, w, !film || kept.is_some())
        .on_hover_text(help)
        .clicked()
    {
        if film {
            if let Some(own) = kept {
                s.grain = own;
            }
        } else {
            ui.data_mut(|d| d.insert_temp(kept_id, s.grain));
            s.grain = GrainSpec::default();
        }
    }
    if widgets::neon_button(ui, "Randomise", w, true)
        .on_hover_text(help::RANDOMISE)
        .clicked()
    {
        randomise_grain(s);
    }
    if widgets::neon_button(ui, "New pattern", w, true)
        .on_hover_text(help::NEW_PATTERN)
        .clicked()
    {
        s.seed = s.seed.wrapping_add(1);
    }
}

/// Print: print stock, exposure and colour in printer points (or slide filters).
pub fn print_section(ui: &mut egui::Ui, s: &mut Style, info: bool) {
    let slide = s.is_slide();
    if info {
        print_info(ui, s);
    }
    if slide {
        widgets::note(
            ui,
            "Slide film is viewed directly: no print stock.",
            help::SLIDE_COLOUR,
        );
    } else {
        let prints = fd_profiles::colour::print_stocks();
        let current = fd_profiles::colour::print_label(&s.print);
        let mut chosen = None;
        if widgets::dials(ui.ctx()) {
            widgets::subtitle(ui, "Print", help::PRINT);
            let options: Vec<Segment> = prints
                .iter()
                .map(|p| Segment {
                    label: p.name,
                    selected: s.print == p.id,
                    enabled: true,
                    help: p.about,
                })
                .collect();
            if let Some(i) = widgets::neon_radios(ui, &options, 2) {
                chosen = Some(prints[i].id);
            }
        } else {
            widgets::dropdown(ui, "print", "Print", &current, help::PRINT, |ui| {
                for p in &prints {
                    if ui
                        .add(egui::Button::selectable(s.print == p.id, p.name))
                        .on_hover_text(p.about)
                        .clicked()
                    {
                        chosen = Some(p.id);
                    }
                }
            });
        }
        if let Some(id) = chosen {
            s.print = id.to_string();
        }
    }
    let p = &mut s.printing;
    let exposure = SliderSpec {
        signed: true,
        ..spec(
            "print.exposure",
            if slide { "Light box" } else { "Print exposure" },
            if slide {
                help::PROJECTION
            } else {
                help::PRINT_EXPOSURE
            },
            (-2.0, 2.0, 0.0, 1.0 / 12.0),
            2,
            " stops",
        )
    };
    widgets::controls(ui, &mut [(&exposure, &mut p.exposure_stops, true)], 1);
    widgets::subtitle(
        ui,
        if slide {
            "Colour filters"
        } else {
            "Printer lights"
        },
        if slide { help::SLIDE_COLOUR } else { help::RED },
    );
    let colour = |id, label, help| SliderSpec {
        signed: true,
        ..spec(id, label, help, (-15.0, 15.0, 0.0, 0.5), 1, " pt")
    };
    let (red, green, blue) = (
        colour("print.red", "Red", help::RED),
        colour("print.green", "Green", help::GREEN),
        colour("print.blue", "Blue", help::BLUE),
    );
    widgets::controls(
        ui,
        &mut [
            (&red, &mut p.red, true),
            (&green, &mut p.green, true),
            (&blue, &mut p.blue, true),
        ],
        3,
    );
    let neutral = p.red == 0.0 && p.green == 0.0 && p.blue == 0.0;
    if widgets::dials(ui.ctx()) {
        // The lab look as an on/off switch, Neutral as a neon push button.
        inset(ui, |ui| {
            let gap = 8.0;
            let w = (ui.available_width() - gap) / 2.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if widgets::neon_switch(ui, "Film's lab look", p.stock_look, w, true)
                    .on_hover_text(help::STOCK_LOOK)
                    .clicked()
                {
                    p.stock_look = !p.stock_look;
                }
                if widgets::neon_button(ui, "Neutral", w, !neutral)
                    .on_hover_text("Set all three printer lights back to 0.")
                    .clicked()
                {
                    p.red = 0.0;
                    p.green = 0.0;
                    p.blue = 0.0;
                }
            });
        });
        return;
    }
    inset(ui, |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(&mut p.stock_look, "Film's lab look")
                .on_hover_text(help::STOCK_LOOK);
            if widgets::text_button(ui, "Neutral", false, !neutral)
                .on_hover_text("Set all three printer lights back to 0.")
                .clicked()
            {
                p.red = 0.0;
                p.green = 0.0;
                p.blue = 0.0;
            }
        });
    });
}

/// The Film section's information: the stock and how it is exposed and developed.
fn film_info(ui: &mut egui::Ui, s: &Style, summary: Option<&ModelSummary>) {
    let films = films();
    widgets::info_pane(ui, |ui| {
        if let Some((_, label, about, kind)) = films.iter().find(|(id, ..)| *id == s.film) {
            let kind = match kind {
                FilmKind::Negative => "colour negative",
                FilmKind::Reversal => "slide film",
            };
            widgets::info_row(ui, "Film", format!("{label}, {kind}"));
            widgets::info_text(ui, about.replace('\n', " "));
        }
        let format = FORMATS
            .iter()
            .find(|(_, mm, _)| (s.format_mm - mm).abs() < 0.5)
            .map_or_else(|| format!("{:.0} mm", s.format_mm), |f| f.0.to_string());
        widgets::info_row(ui, "Format", format!("{format} · enlarged {:.1}×", s.crop));
        let push = PUSHES
            .iter()
            .find(|(_, stops)| (s.push - stops).abs() < 0.17)
            .map_or_else(|| format!("{:+.1} stops", s.push), |p| p.0.to_string());
        widgets::info_row(
            ui,
            "Processing",
            format!("{push} · exposure {:+.2} EV", s.ev_compensation),
        );
        widgets::info_row(ui, "Interlayer", format!("{:.2}×", s.interlayer));
        if let Some(m) = summary {
            widgets::info_row(ui, "Calibration", m.level.label());
        }
    });
}

/// The Print section's information: the print stock and how it is timed.
fn print_info(ui: &mut egui::Ui, s: &Style) {
    let p = &s.printing;
    widgets::info_pane(ui, |ui| {
        if s.is_slide() {
            widgets::info_row(ui, "Print", "None: slide film is viewed directly");
            widgets::info_row(ui, "Light box", format!("{:+.2} stops", p.exposure_stops));
            widgets::info_row(
                ui,
                "Filters",
                format!("R {:+.1} · G {:+.1} · B {:+.1}", p.red, p.green, p.blue),
            );
        } else {
            let prints = fd_profiles::colour::print_stocks();
            if let Some(stock) = prints.iter().find(|q| q.id == s.print) {
                widgets::info_row(ui, "Print", stock.name);
                widgets::info_text(ui, stock.about);
            }
            widgets::info_row(ui, "Exposure", format!("{:+.2} stops", p.exposure_stops));
            widgets::info_row(
                ui,
                "Printer lights",
                format!("R {:+.1} · G {:+.1} · B {:+.1}", p.red, p.green, p.blue),
            );
            let look = if p.stock_look {
                "The film's lab look"
            } else {
                "Strictly neutral greys"
            };
            widgets::info_row(ui, "Timing", look);
        }
    });
}

fn model_panel(ui: &mut egui::Ui, summary: Option<&ModelSummary>) {
    let Some(summary) = summary else {
        ui.colored_label(ui.visuals().warn_fg_color, "Unknown film or print stock.");
        return;
    };
    curve_plot(ui, summary);
    widgets::info_row(ui, "Print", summary.print_name);
    widgets::info_row(ui, "Calibration", summary.level.label());
}

/// Density vs log exposure per layer, with the metered mid-grey marked.
fn curve_plot(ui: &mut egui::Ui, summary: &ModelSummary) {
    let width = ui.available_width().min(320.0);
    let (response, painter) = ui.allocate_painter(Vec2::new(width, 120.0), Sense::hover());
    let rect = response.rect.shrink(4.0);
    let (x0, x1, y1) = (-3.0, 2.5, 3.5);
    let to_screen = |lh: f64, d: f64| {
        Pos2::new(
            rect.min.x + ((lh - x0) / (x1 - x0)) as f32 * rect.width(),
            rect.max.y - (d.min(y1) / y1) as f32 * rect.height(),
        )
    };
    let grid = Stroke::new(0.5, ui.visuals().weak_text_color().gamma_multiply(0.5));
    for d in [0.0, 1.0, 2.0, 3.0] {
        painter.line_segment([to_screen(x0, d), to_screen(x1, d)], grid);
    }
    for lh in [-3.0, -2.0, -1.0, 0.0, 1.0, 2.0] {
        painter.line_segment([to_screen(lh, 0.0), to_screen(lh, y1)], grid);
    }
    let grey = Stroke::new(1.0, ui.visuals().weak_text_color());
    painter.line_segment([to_screen(0.0, 0.0), to_screen(0.0, y1)], grey);
    let colours = [
        Color32::from_rgb(220, 80, 70),
        Color32::from_rgb(80, 180, 90),
        Color32::from_rgb(80, 130, 230),
    ];
    for (curve, colour) in summary.curves.iter().zip(colours) {
        let points: Vec<Pos2> = curve.iter().map(|&(lh, d)| to_screen(lh, d)).collect();
        painter.add(egui::Shape::line(points, Stroke::new(1.5, colour)));
    }
    response.on_hover_text(help::CURVES);
}
