//! Plates, print processes, image colours and papers.
//!
//! **Every value here is illustrative.** The curve shapes, exposure scales and maximum
//! densities follow the qualitative record of each process (platinum and salt are long
//! scale and soft, gum is short scale per coat and built up in layers, carbon has deep
//! blacks, cyanotype absorbs red), with numbers chosen by eye. None is fitted to a
//! measurement. Colours are the absorption of the image substance in red, green and
//! blue relative to green; papers are base reflectances and texture scales chosen by eye.

use fd_core::CalibrationLevel;

/// The plate's (or film's) colour sensitivity: how it weighs the scene's red, green and
/// blue light. Weights sum to 1, so a grey scene exposes the same on every plate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub weights: [f64; 3],
    /// Rough speed, for file names only (period plates had no ISO rating).
    pub ei: f64,
}

/// How the image substance colours the print: absorption in red, green and blue per unit
/// of (green) density.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageColour {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub absorb: [f64; 3],
}

/// One print curve: density above the paper against log10 print exposure, rising from the
/// paper's white at `h = 0` along a line `scale` long to `dmax`, with rounded ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneCurve {
    /// Exposure scale: log10 exposure from first tone to near maximum density.
    pub scale: f64,
    /// Maximum density above the paper (green).
    pub dmax: f64,
    /// Rounding of the toe and shoulder, in log10 exposure.
    pub toe: f64,
    pub shoulder: f64,
}

/// How a process builds its image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layers {
    /// One sensitised coat (platinum, salt, cyanotype, carbon, …).
    Single(ToneCurve),
    /// Gum bichromate: short-scale coats printed one over another, each given less
    /// exposure than the last, so later coats add density only in the shadows.
    Gum { coat: ToneCurve, default_coats: u8 },
    /// A platinum print with gum coats printed over it in register.
    OverPlatinum {
        base: ToneCurve,
        base_colour: [f64; 3],
        coat: ToneCurve,
        default_coats: u8,
    },
}

/// The marks a way of working leaves in the print.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marks {
    /// Uneven coating that follows the paper's fibres.
    Fibre,
    /// Cross-hatched sweeps of a sponge or soft brush over regions, not following forms
    /// (gum worked under water).
    CrossHatch,
    /// Soft pools where wet pigment ran (gum allowed to run: a watercolour effect).
    Pools,
    /// Ink dabbed with a stippling brush: granular and blotchy (bromoil, hard ink).
    Stipple,
    /// Finer, smoother stipple (bromoil, soft ink thinned with oil).
    SoftStipple,
    /// The fine resin grain of a gravure plate.
    Aquatint,
    /// Broad regions developed with a brush, the rest held back: a wash drawing
    /// (platinum developed under glycerine).
    Wash,
}

/// How a print was developed and worked by hand. Shapes are from the period and modern
/// accounts in `docs/research/pictorialist-presets.md`; the numbers are chosen by eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Working {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub marks: Marks,
    /// Strength of the marks (×1 on the Brushwork slider).
    pub strength: f64,
    /// Size of the marks, mm (0: the paper's tooth).
    pub size_mm: f64,
    /// 0: marks darken and lighten alike; 1: they only lighten (pigment taken away).
    pub lift: f64,
    /// How much the work spares the shadows: 0 even; 1 highlights and mid-tones only
    /// ("shadows are hard to lift").
    pub spare_shadows: f64,
    /// How much clearing follows the paper's grain (the tips of the grain abrade first).
    pub grain: f64,
    /// Running of the wet image, mm: a watercolour softness.
    pub run_mm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrintProcess {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub layers: Layers,
    /// Image colours; the first is the default.
    pub colours: &'static [ImageColour],
    /// Density of the highlight stain (green).
    pub stain: f64,
    /// How far the image sinks into the paper's fibres, mm (softens fine detail).
    pub sink_mm: f64,
    /// Ways of developing and working the print; the first is the default.
    pub workings: &'static [Working],
    pub default_paper: &'static str,
    pub level: CalibrationLevel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// Reflectance of the bare paper, linear R, G, B.
    pub base: [f64; 3],
    /// Size of the paper's tooth (surface relief), mm.
    pub tooth_mm: f64,
    /// Strength of its texture.
    pub texture: f64,
    /// Fibre elongation along the sheet (1 = round).
    pub stretch: f64,
}

pub const PLATES: [Plate; 3] = [
    Plate {
        id: "blue-sensitive",
        name: "Blue-sensitive plate",
        about: "Collodion and the first dry plates saw almost only blue light: skies burn out white,\nreds and yellows print nearly black, skin looks freckled and weathered.",
        weights: [0.0, 0.1, 0.9],
        ei: 2.0,
    },
    Plate {
        id: "orthochromatic",
        name: "Orthochromatic plate",
        about: "Sensitive to blue and green but blind to red: the usual plate of the Pictorialist years.\nSkies are pale, foliage holds detail, lips and red flowers go dark.",
        weights: [0.02, 0.43, 0.55],
        ei: 25.0,
    },
    Plate {
        id: "panchromatic",
        name: "Panchromatic plate",
        about: "Sensitive to all colours, close to how the eye sees brightness. Rare before the 1910s.",
        weights: [0.3, 0.5, 0.2],
        ei: 50.0,
    },
];

const PLATINUM_COLOURS: &[ImageColour] = &[
    ImageColour {
        id: "neutral",
        name: "Cool",
        about: "Pure platinum developed cold: a neutral, slightly warm black.",
        absorb: [0.97, 1.0, 1.06],
    },
    ImageColour {
        id: "warm",
        name: "Warm",
        about: "Developed hot: a warmer, brownish black.",
        absorb: [0.88, 1.0, 1.22],
    },
];

const PALLADIUM_COLOURS: &[ImageColour] = &[
    ImageColour {
        id: "brown",
        name: "Brown",
        about: "Palladium's warm brown-black.",
        absorb: [0.82, 1.0, 1.32],
    },
    ImageColour {
        id: "split",
        name: "With platinum",
        about: "Palladium mixed with platinum: between the two.",
        absorb: [0.9, 1.0, 1.18],
    },
];

const SALT_COLOURS: &[ImageColour] = &[
    ImageColour {
        id: "untoned",
        name: "Untoned",
        about: "The red-brown of an untoned salted paper print.",
        absorb: [0.72, 1.0, 1.3],
    },
    ImageColour {
        id: "gold",
        name: "Gold toned",
        about: "Gold toning turns the image purple-brown and makes it more permanent.",
        absorb: [0.95, 1.07, 1.05],
    },
];

const CYANOTYPE_COLOURS: &[ImageColour] = &[
    ImageColour {
        id: "untoned",
        name: "Prussian blue",
        about: "Cyanotype's Prussian blue: it absorbs red light and passes blue.",
        absorb: [1.45, 0.8, 0.28],
    },
    ImageColour {
        id: "tea",
        name: "Tea toned",
        about: "Toned in tannin (tea): a dark blue-black on a stained, warmer paper.",
        absorb: [1.1, 1.0, 0.8],
    },
];

const VANDYKE_COLOURS: &[ImageColour] = &[
    ImageColour {
        id: "brown",
        name: "Brown",
        about: "The deep brown of an untoned Van Dyke (kallitype) print.",
        absorb: [0.76, 1.0, 1.42],
    },
    ImageColour {
        id: "gold",
        name: "Gold toned",
        about: "Gold toning cools the brown towards black.",
        absorb: [0.9, 1.0, 1.12],
    },
];

const PIGMENTS: &[ImageColour] = &[
    ImageColour {
        id: "umber",
        name: "Burnt umber",
        about: "A warm brown earth pigment.",
        absorb: [0.8, 1.0, 1.3],
    },
    ImageColour {
        id: "lamp-black",
        name: "Lamp black",
        about: "Carbon black: neutral.",
        absorb: [1.0, 1.0, 1.02],
    },
    ImageColour {
        id: "prussian",
        name: "Prussian blue",
        about: "A deep, cold blue.",
        absorb: [1.35, 0.85, 0.4],
    },
    ImageColour {
        id: "red",
        name: "Venetian red",
        about: "A brick-red earth pigment.",
        absorb: [0.55, 1.0, 1.1],
    },
    ImageColour {
        id: "green",
        name: "Green earth",
        about: "A muted green earth pigment.",
        absorb: [1.15, 0.8, 1.1],
    },
];

const CARBON_COLOURS: &[ImageColour] = &[
    ImageColour {
        id: "warm-black",
        name: "Warm black",
        about: "Carbon tissue with a warm black pigment.",
        absorb: [0.92, 1.0, 1.1],
    },
    ImageColour {
        id: "black",
        name: "Engraving black",
        about: "A neutral, deep black.",
        absorb: [1.0, 1.0, 1.0],
    },
    ImageColour {
        id: "red-chalk",
        name: "Red chalk",
        about: "A red-brown tissue, like a red chalk drawing.",
        absorb: [0.55, 1.0, 1.15],
    },
];

const INKS: &[ImageColour] = &[
    ImageColour {
        id: "black",
        name: "Black ink",
        about: "A slightly warm black printing ink.",
        absorb: [1.0, 1.0, 1.04],
    },
    ImageColour {
        id: "brown",
        name: "Brown ink",
        about: "A brown printing ink.",
        absorb: [0.8, 1.0, 1.28],
    },
];

const GRAVURE_INKS: &[ImageColour] = &[
    ImageColour {
        id: "warm-black",
        name: "Warm black",
        about: "A warm black intaglio ink.",
        absorb: [0.94, 1.0, 1.1],
    },
    ImageColour {
        id: "sepia",
        name: "Sepia",
        about: "A brown intaglio ink.",
        absorb: [0.78, 1.0, 1.3],
    },
];

/// Developed in a tray, left alone.
const TRAY: Working = Working {
    id: "tray",
    name: "Tray developed",
    about: "Developed in a tray and left alone, as in Frederick H. Evans's unmanipulated prints:\nonly the coating's slight unevenness along the paper's fibres.",
    marks: Marks::Fibre,
    strength: 0.08,
    size_mm: 0.0,
    lift: 0.0,
    spare_shadows: 0.0,
    grain: 0.0,
    run_mm: 0.0,
};

const SILVER_IRON: &[Working] = &[TRAY];

const PLATINUM_WORKINGS: &[Working] = &[
    TRAY,
    Working {
        id: "glycerine",
        name: "Glycerine, brushed",
        about: "Keiley and Stieglitz's method (Camera Notes, 1900): the print is coated in glycerine, which holds\ndevelopment back, and chosen areas are brought out with developer on a brush, like a wash drawing.",
        marks: Marks::Wash,
        strength: 0.7,
        size_mm: 30.0,
        lift: 1.0,
        spare_shadows: 0.7,
        grain: 0.0,
        run_mm: 0.0,
    },
];

const GUM_WORKINGS: &[Working] = &[
    Working {
        id: "brushed",
        name: "Brushed",
        about: "Worked under water with a sponge, soft brush or water jet: highlights and mid-tones lifted in\ncross-hatched sweeps over whole areas, abrading the tips of the paper grain. Shadows are hard to lift.",
        marks: Marks::CrossHatch,
        strength: 0.9,
        size_mm: 5.0,
        lift: 1.0,
        spare_shadows: 0.85,
        grain: 0.6,
        run_mm: 0.0,
    },
    Working {
        id: "floated",
        name: "Floated",
        about: "Developed hands-off, floated face down on trays of still water (\"automatic development\"):\neven clearing, with the paper grain showing through the pigment.",
        marks: Marks::Fibre,
        strength: 0.35,
        size_mm: 0.0,
        lift: 0.8,
        spare_shadows: 0.6,
        grain: 0.0,
        run_mm: 0.0,
    },
    Working {
        id: "running",
        name: "Running",
        about: "The gum allowed to run while wet: Demachy wanted a slight tendency to run, and a strong one for\na watercolour effect. Soft pools and softened edges.",
        marks: Marks::Pools,
        strength: 0.6,
        size_mm: 6.0,
        lift: 0.6,
        spare_shadows: 0.5,
        grain: 0.2,
        run_mm: 0.25,
    },
];

const BROMOIL_WORKINGS: &[Working] = &[
    Working {
        id: "hard-ink",
        name: "Hard ink",
        about: "Hard ink dabbed on with a stag's-foot brush: a granular, etching-like surface. Shadows are built\nfrom thin films; highlights cleared by \"hopping\" a clean brush. Suits rough, coarse prints.",
        marks: Marks::Stipple,
        strength: 0.65,
        size_mm: 0.9,
        lift: 0.4,
        spare_shadows: 0.6,
        grain: 0.3,
        run_mm: 0.0,
    },
    Working {
        id: "soft-ink",
        name: "Soft ink",
        about: "Ink thinned with linseed oil or varnish and pounded in with a hog-bristle brush: misty, fully\nmodelled work with a finer, smoother stipple.",
        marks: Marks::SoftStipple,
        strength: 0.45,
        size_mm: 0.5,
        lift: 0.2,
        spare_shadows: 0.5,
        grain: 0.2,
        run_mm: 0.12,
    },
];

const GRAVURE_WORKINGS: &[Working] = &[Working {
    id: "aquatint",
    name: "Aquatint",
    about: "Etched through an aquatint resin grain and printed in ink: an even, fine grain.",
    marks: Marks::Aquatint,
    strength: 0.35,
    size_mm: 0.12,
    lift: 0.0,
    spare_shadows: 0.0,
    grain: 0.0,
    run_mm: 0.0,
}];

const PLATINUM_CURVE: ToneCurve = ToneCurve {
    scale: 1.9,
    dmax: 1.45,
    toe: 0.35,
    shoulder: 0.3,
};

pub const PROCESSES: [PrintProcess; 10] = [
    PrintProcess {
        id: "platinum",
        name: "Platinum",
        about: "Platinum (platinotype): a very long, gentle scale with delicate highlights and soft, matte\nblacks sunk into the paper. The favourite of the Photo-Secession.",
        layers: Layers::Single(PLATINUM_CURVE),
        colours: PLATINUM_COLOURS,
        stain: 0.01,
        sink_mm: 0.06,
        workings: PLATINUM_WORKINGS,
        default_paper: "rag",
        level: CalibrationLevel::Illustrative,
    },
    PrintProcess {
        id: "palladium",
        name: "Palladium",
        about: "Palladium: like platinum, a little shorter in scale and warmer, brown-black.",
        layers: Layers::Single(ToneCurve {
            scale: 1.75,
            dmax: 1.4,
            toe: 0.35,
            shoulder: 0.3,
        }),
        colours: PALLADIUM_COLOURS,
        stain: 0.015,
        sink_mm: 0.06,
        workings: PLATINUM_WORKINGS,
        default_paper: "rag",
        level: CalibrationLevel::Illustrative,
    },
    PrintProcess {
        id: "salt",
        name: "Salt print",
        about: "Salted paper: silver in the paper's fibres, printed out in daylight. Very long scale,\nlow contrast, red-brown unless toned, and soft from sinking into the sheet.",
        layers: Layers::Single(ToneCurve {
            scale: 2.0,
            dmax: 1.25,
            toe: 0.4,
            shoulder: 0.4,
        }),
        colours: SALT_COLOURS,
        stain: 0.03,
        sink_mm: 0.09,
        workings: SILVER_IRON,
        default_paper: "writing",
        level: CalibrationLevel::Illustrative,
    },
    PrintProcess {
        id: "cyanotype",
        name: "Cyanotype",
        about: "Cyanotype (blueprint): iron salts printed out to Prussian blue. Long scale, simple to coat\nby brush.",
        layers: Layers::Single(ToneCurve {
            scale: 1.6,
            dmax: 1.3,
            toe: 0.3,
            shoulder: 0.3,
        }),
        colours: CYANOTYPE_COLOURS,
        stain: 0.01,
        sink_mm: 0.07,
        workings: SILVER_IRON,
        default_paper: "watercolour",
        level: CalibrationLevel::Illustrative,
    },
    PrintProcess {
        id: "vandyke",
        name: "Van Dyke brown",
        about: "Van Dyke brown (a kallitype): iron and silver, a deep brown with a shorter scale than platinum.",
        layers: Layers::Single(ToneCurve {
            scale: 1.7,
            dmax: 1.35,
            toe: 0.3,
            shoulder: 0.3,
        }),
        colours: VANDYKE_COLOURS,
        stain: 0.02,
        sink_mm: 0.07,
        workings: SILVER_IRON,
        default_paper: "watercolour",
        level: CalibrationLevel::Illustrative,
    },
    PrintProcess {
        id: "gum",
        name: "Gum bichromate",
        about: "Gum bichromate: pigment in gum arabic, hardened by light and washed out with water and brush.\nEach coat has a very short scale; several coats build the range. Highly hand-worked.",
        layers: Layers::Gum {
            coat: ToneCurve {
                scale: 0.75,
                dmax: 0.6,
                toe: 0.15,
                shoulder: 0.15,
            },
            default_coats: 3,
        },
        colours: PIGMENTS,
        stain: 0.02,
        sink_mm: 0.0,
        workings: GUM_WORKINGS,
        default_paper: "watercolour-rough",
        level: CalibrationLevel::Illustrative,
    },
    PrintProcess {
        id: "gum-platinum",
        name: "Gum over platinum",
        about: "A platinum print with gum coats printed over it in register: platinum's long scale and detail,\nwith the gum's colour and depth in the shadows.",
        layers: Layers::OverPlatinum {
            base: PLATINUM_CURVE,
            base_colour: [0.9, 1.0, 1.18],
            coat: ToneCurve {
                scale: 0.8,
                dmax: 0.45,
                toe: 0.15,
                shoulder: 0.15,
            },
            default_coats: 1,
        },
        colours: PIGMENTS,
        stain: 0.015,
        sink_mm: 0.05,
        workings: GUM_WORKINGS,
        default_paper: "watercolour",
        level: CalibrationLevel::Illustrative,
    },
    PrintProcess {
        id: "carbon",
        name: "Carbon",
        about: "Carbon transfer: pigmented gelatin, hardened by light and transferred to its final paper.\nDeep blacks with a slight relief, and permanent.",
        layers: Layers::Single(ToneCurve {
            scale: 1.3,
            dmax: 1.85,
            toe: 0.25,
            shoulder: 0.25,
        }),
        colours: CARBON_COLOURS,
        stain: 0.0,
        sink_mm: 0.0,
        workings: SILVER_IRON,
        default_paper: "bristol",
        level: CalibrationLevel::Illustrative,
    },
    PrintProcess {
        id: "bromoil",
        name: "Bromoil",
        about: "Bromoil: a bromide print bleached and tanned, then inked by hand with a stippling brush.\nThe printer decides where ink takes: soft, painterly and blotchy.",
        layers: Layers::Single(ToneCurve {
            scale: 1.2,
            dmax: 1.55,
            toe: 0.3,
            shoulder: 0.25,
        }),
        colours: INKS,
        stain: 0.0,
        sink_mm: 0.0,
        workings: BROMOIL_WORKINGS,
        default_paper: "watercolour",
        level: CalibrationLevel::Illustrative,
    },
    PrintProcess {
        id: "gravure",
        name: "Photogravure",
        about: "Photogravure: the image etched into a copper plate through an aquatint grain and printed in ink.\nRich, velvety shadows and a fine grain; the process of Camera Work.",
        layers: Layers::Single(ToneCurve {
            scale: 1.5,
            dmax: 1.6,
            toe: 0.3,
            shoulder: 0.3,
        }),
        colours: GRAVURE_INKS,
        stain: 0.01,
        sink_mm: 0.03,
        workings: GRAVURE_WORKINGS,
        default_paper: "japanese",
        level: CalibrationLevel::Illustrative,
    },
];

pub const PAPERS: [Paper; 6] = [
    Paper {
        id: "rag",
        name: "Smooth rag",
        about: "A smooth cotton rag paper, as used for platinum: fine fibres, a gentle surface.",
        base: [0.9, 0.885, 0.84],
        tooth_mm: 0.35,
        texture: 0.5,
        stretch: 3.0,
    },
    Paper {
        id: "writing",
        name: "Writing paper",
        about: "A thin, smooth writing paper, as salted for the first paper prints.",
        base: [0.92, 0.9, 0.85],
        tooth_mm: 0.25,
        texture: 0.4,
        stretch: 2.0,
    },
    Paper {
        id: "watercolour",
        name: "Watercolour, cold press",
        about: "A medium-textured watercolour paper: visible tooth in flat tones.",
        base: [0.91, 0.895, 0.85],
        tooth_mm: 0.8,
        texture: 1.0,
        stretch: 1.3,
    },
    Paper {
        id: "watercolour-rough",
        name: "Watercolour, rough",
        about: "A rough watercolour paper: strong tooth that breaks up fine detail, favoured for gum.",
        base: [0.91, 0.89, 0.83],
        tooth_mm: 1.6,
        texture: 1.4,
        stretch: 1.2,
    },
    Paper {
        id: "japanese",
        name: "Japanese tissue",
        about: "A thin, warm Japanese tissue (gampi) with long fibres, often used for gravures.",
        base: [0.92, 0.88, 0.77],
        tooth_mm: 0.4,
        texture: 0.6,
        stretch: 6.0,
    },
    Paper {
        id: "bristol",
        name: "Smooth Bristol",
        about: "A hard, smooth board: almost no texture.",
        base: [0.92, 0.915, 0.89],
        tooth_mm: 0.2,
        texture: 0.2,
        stretch: 1.0,
    },
];

pub fn plate(id: &str) -> Option<Plate> {
    PLATES.iter().copied().find(|p| p.id == id)
}

pub fn process(id: &str) -> Option<PrintProcess> {
    PROCESSES.iter().copied().find(|p| p.id == id)
}

pub fn paper(id: &str) -> Option<Paper> {
    PAPERS.iter().copied().find(|p| p.id == id)
}

impl PrintProcess {
    /// The image colour `id`, or the process's default when `id` is empty or unknown.
    pub fn colour(&self, id: &str) -> ImageColour {
        self.colours
            .iter()
            .copied()
            .find(|c| c.id == id)
            .unwrap_or(self.colours[0])
    }

    /// The way of working `id`, or the process's default when `id` is empty or unknown.
    pub fn working(&self, id: &str) -> Working {
        self.workings
            .iter()
            .copied()
            .find(|w| w.id == id)
            .unwrap_or(self.workings[0])
    }

    /// Whether the process is built from gum coats (and so has a coat count).
    pub fn has_coats(&self) -> bool {
        !matches!(self.layers, Layers::Single(_))
    }

    /// The process's own coat count.
    pub fn default_coats(&self) -> u8 {
        match self.layers {
            Layers::Single(_) => 1,
            Layers::Gum { default_coats, .. } | Layers::OverPlatinum { default_coats, .. } => {
                default_coats
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_defaults_exist() {
        for (i, p) in PROCESSES.iter().enumerate() {
            assert!(PROCESSES[i + 1..].iter().all(|o| o.id != p.id), "{}", p.id);
            assert!(paper(p.default_paper).is_some(), "{}", p.default_paper);
            assert!(!p.colours.is_empty());
            assert!(!p.workings.is_empty());
        }
        for (i, p) in PAPERS.iter().enumerate() {
            assert!(PAPERS[i + 1..].iter().all(|o| o.id != p.id), "{}", p.id);
        }
        for p in PLATES {
            assert!(
                (p.weights.iter().sum::<f64>() - 1.0).abs() < 1e-9,
                "{}",
                p.id
            );
        }
    }

    #[test]
    fn unknown_colour_falls_back_to_the_default() {
        let gum = process("gum").unwrap();
        assert_eq!(gum.colour("").id, "umber");
        assert_eq!(gum.colour("prussian").id, "prussian");
        assert_eq!(gum.colour("nope").id, "umber");
    }
}
