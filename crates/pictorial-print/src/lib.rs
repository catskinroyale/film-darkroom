//! Pictorialist printing (design 0005).
//!
//! ```text
//! SceneImage ─► plate sensitivity (blue-sensitive, ortho, pan) ─► soft-focus lens (light)
//!            ─► log ─► negative, its contrast made for the print process
//!            ─► print light through the negative ─► print diffusion, edge burning (hand work)
//!            ─► the process's curve(s): one coat, or gum coats built up ─► image colour
//!            ─► the way it was worked (brushed, floated, run, inked, glycerine), paper
//!               texture, hand-coated border, sinking into the fibres
//!            ─► reflected off the paper: display-linear Rec.709
//! ```
//!
//! Exposure is relative: 1.0 is the metered mid-grey (scene value 0.18), and scene log
//! exposure `x = log10(E / 0.18)` is 0 there. The print is timed so that grey prints as a
//! mid-tone on every process; print exposure, edge burning and diffusion are on top.
//! Paper and process textures are keyed on positions in millimetres of the print, so the
//! preview, 1:1 crops and the export show the same sheet.
//!
//! Every process, paper and plate is illustrative ([`stock`]).

pub mod stock;

pub use stock::{
    ImageColour, Layers, Marks, PAPERS, PLATES, PROCESSES, Paper, Plate, PrintProcess, ToneCurve,
    Working, paper, plate, process,
};

use fd_core::{FilmGeometry, Plane, SceneImage, blur, noise};
use rayon::prelude::*;

/// Scene value metered as mid-grey.
pub const GREY: f64 = 0.18;
const LOG10_2: f64 = std::f64::consts::LOG10_2;
/// Scene log range a normal negative spans (about 7 stops, deep shadow to highlight).
const SCENE_RANGE: f64 = 2.1;
/// Fog and base of the negative.
const NEGATIVE_FOG: f64 = 0.12;
/// Most (green) density hand work can lift: the soft, least hardened top of the image.
const LIFTABLE: f64 = 0.8;
/// Each gum coat gets this share of a coat's scale less exposure than the one before.
const COAT_STEP: f64 = 0.7;
/// Green density above the paper that metered grey prints at (capped at half the
/// process's maximum, for short single coats).
const GREY_PRINT_DENSITY: f64 = 0.7;

/// Smooth ramp: `k ln(1 + e^(u/k))`, 0 far below 0 and `u` far above.
fn softplus(u: f64, k: f64) -> f64 {
    let z = u / k;
    if z > 30.0 {
        u
    } else if z < -30.0 {
        0.0
    } else {
        k * z.exp().ln_1p()
    }
}

impl ToneCurve {
    /// Density above the paper at log10 print exposure `h` (0 = the first tone).
    pub fn density(&self, h: f64) -> f64 {
        self.dmax / self.scale * (softplus(h, self.toe) - softplus(h - self.scale, self.shoulder))
    }
}

/// The soft-focus lens: a sharp image with a glow of uncorrected spherical aberration
/// laid over it, mixed in light (so highlights spread into shadows, not the reverse).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// Share of the light in the glow, 0 (sharp) to 1.
    pub softness: f64,
    /// Glow spread (σ) as a share of the frame width.
    pub halo: f64,
}

impl Default for Lens {
    fn default() -> Self {
        Self {
            softness: 0.0,
            halo: 0.006,
        }
    }
}

/// Hand work in the darkroom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandWork {
    /// Extra print exposure towards the edges and corners, stops.
    pub burn: f64,
    /// Share of the print light passed through a diffuser, 0–1. Thin (shadow) areas of
    /// the negative spread dark into the highlights.
    pub diffusion: f64,
    /// Diffusion spread (σ) as a share of the frame width.
    pub diffusion_size: f64,
    /// Width of the hand-coated border as a share of the frame width: the sensitiser is
    /// brushed on and stops short of the edges, leaving ragged bare paper. 0: none.
    pub border: f64,
    /// Multiplier on the strength of the working's marks (brushing, stipple, coating).
    pub unevenness: f64,
}

impl Default for HandWork {
    fn default() -> Self {
        Self {
            burn: 0.0,
            diffusion: 0.0,
            diffusion_size: 0.004,
            border: 0.0,
            unevenness: 1.0,
        }
    }
}

/// A crop's place in the full frame, at the crop's resolution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub origin: [u32; 2],
    pub frame: [usize; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub seed: u64,
    /// Width of film (plate) the image spans: sets the print's size in mm.
    pub geometry: FilmGeometry,
    /// Camera exposure compensation, stops: changes the negative's character; the print is
    /// still timed for grey.
    pub ev_compensation: f64,
    pub lens: Lens,
    /// Multiplier on the negative's contrast (1 = made for this process).
    pub negative_contrast: f64,
    /// Print exposure relative to the timed print, stops (+ is darker).
    pub print_exposure: f64,
    /// Gum coats (gum processes only; 0 = the process's own count).
    pub coats: u8,
    /// Multiplier on the paper's texture.
    pub texture: f64,
    pub hand: HandWork,
    pub region: Option<Region>,
}

/// Everything resolved for one print: the negative's contrast, the print timing and the
/// curve stack.
#[derive(Clone, Copy, Debug)]
pub struct Print {
    pub process: PrintProcess,
    pub colour: ImageColour,
    pub paper: Paper,
    pub plate: Plate,
    pub working: Working,
    /// Negative contrast (density per scene log exposure on the straight line).
    pub gamma: f64,
    pub coats: u8,
    /// Log10 print light at the paper with no negative (sets the timing).
    pub light: f64,
    ev_log: f64,
}

impl Print {
    pub fn new(
        process: PrintProcess,
        colour: ImageColour,
        working: Working,
        paper: Paper,
        plate: Plate,
        settings: &Settings,
    ) -> Self {
        let coats = match settings.coats {
            0 => process.default_coats(),
            n => n.clamp(1, 4),
        };
        let mut print = Self {
            process,
            colour,
            paper,
            plate,
            working,
            gamma: 0.0,
            coats,
            light: 0.0,
            ev_log: settings.ev_compensation * LOG10_2,
        };
        print.gamma = print.print_range() / SCENE_RANGE * settings.negative_contrast.max(0.1);
        // Time the print: metered grey (as exposed) prints at the target density.
        let target = GREY_PRINT_DENSITY.min(0.5 * print.green_density(20.0));
        let grey_h = -print.negative_density(print.ev_log);
        let (mut lo, mut hi) = (-6.0, 10.0);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if print.green_density(mid + grey_h) < target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        print.light = 0.5 * (lo + hi) + settings.print_exposure * LOG10_2;
        print
    }

    /// The exposure scale the negative is made for: one coat's, or the stacked coats'.
    pub fn print_range(&self) -> f64 {
        match self.process.layers {
            Layers::Single(c) | Layers::OverPlatinum { base: c, .. } => c.scale,
            Layers::Gum { coat, .. } => {
                coat.scale * (1.0 + COAT_STEP * f64::from(self.coats.saturating_sub(1)))
            }
        }
    }

    /// Negative density at scene log exposure `x` (as exposed, EV included).
    pub fn negative_density(&self, x: f64) -> f64 {
        NEGATIVE_FOG + self.gamma * (softplus(x + 1.5, 0.25) - 0.6 * softplus(x - 1.4, 0.5))
    }

    /// The negative's density range from a deep shadow (zone I) to a bright highlight
    /// (zone VIII) of a normally exposed scene.
    pub fn negative_range(&self) -> f64 {
        self.negative_density(0.9 + self.ev_log) - self.negative_density(-1.2 + self.ev_log)
    }

    fn coat_sum(&self, coat: ToneCurve, h: f64) -> f64 {
        (0..self.coats)
            .map(|i| coat.density(h - f64::from(i) * COAT_STEP * coat.scale))
            .sum()
    }

    /// Print densities above the paper (R, G, B) at log10 print exposure `h`.
    pub fn density(&self, h: f64) -> [f64; 3] {
        let a = self.colour.absorb;
        let stain = self.process.stain;
        match self.process.layers {
            Layers::Single(c) => {
                let d = c.density(h) + stain;
                a.map(|k| k * d)
            }
            Layers::Gum { coat, .. } => {
                let d = self.coat_sum(coat, h) + stain;
                a.map(|k| k * d)
            }
            Layers::OverPlatinum {
                base,
                base_colour,
                coat,
                ..
            } => {
                let (b, g) = (base.density(h) + stain, self.coat_sum(coat, h));
                [0, 1, 2].map(|c| base_colour[c] * b + a[c] * g)
            }
        }
    }

    fn green_density(&self, h: f64) -> f64 {
        self.density(h)[1]
    }

    /// Log10 print exposure through the negative at scene log exposure `x` (EV excluded).
    fn print_h(&self, x: f64) -> f64 {
        self.light - self.negative_density(x + self.ev_log)
    }

    /// Print density (green, with stain) against scene stops from metered grey, without
    /// texture or hand work: the tone curve the Develop panel plots.
    pub fn tone_curve(&self, lo_stops: f64, hi_stops: f64, n: usize) -> Vec<(f64, f64)> {
        (0..n)
            .map(|i| {
                let stops = lo_stops + (hi_stops - lo_stops) * i as f64 / (n - 1).max(1) as f64;
                (stops, self.green_density(self.print_h(stops * LOG10_2)))
            })
            .collect()
    }

    /// Display-linear colour of the print at scene log exposure `x`, untextured.
    pub fn colour_at(&self, x: f64) -> [f64; 3] {
        let d = self.density(self.print_h(x));
        let white = self.paper.base.iter().copied().fold(0.0, f64::max);
        [0, 1, 2].map(|c| self.paper.base[c] / white * 10f64.powf(-d[c]))
    }
}

pub struct Rendered {
    /// Display-linear Rec.709, 1.0 = the brightest channel of bare paper.
    pub image: [Plane; 3],
}

/// Value noise on a millimetre lattice: smooth, zero mean, keyed on print position.
fn value_noise(seed: u64, stream: u32, u: f64, v: f64) -> f64 {
    let (fu, fv) = (u.floor(), v.floor());
    let (tu, tv) = (u - fu, v - fv);
    let (su, sv) = (tu * tu * (3.0 - 2.0 * tu), tv * tv * (3.0 - 2.0 * tv));
    let (iu, iv) = (fu as i64, fv as i64);
    let g = |du: i64, dv: i64| {
        // Lattice indices wrap into u32: the sheet is far smaller than 4·10⁹ cells.
        f64::from(noise::gaussian(
            seed,
            stream,
            (iu + du) as u32,
            (iv + dv) as u32,
        ))
    };
    let top = g(0, 0) + (g(1, 0) - g(0, 0)) * su;
    let bottom = g(0, 1) + (g(1, 1) - g(0, 1)) * su;
    // Bilinear blending of unit Gaussians loses variance; ×1.6 brings it back near 1.
    1.6 * (top + (bottom - top) * sv)
}

/// Two octaves of value noise with cells `cell_mm` across (×`stretch` along the rotated
/// x axis). Octaves finer than about two pixels fade out: a pixel averages them away.
#[allow(clippy::too_many_arguments)]
fn texture_field(
    seed: u64,
    stream: u32,
    x_mm: f64,
    y_mm: f64,
    cell_mm: f64,
    stretch: f64,
    angle: f64,
    px_mm: f64,
) -> f64 {
    let (s, c) = angle.sin_cos();
    let (rx, ry) = (c * x_mm + s * y_mm, -s * x_mm + c * y_mm);
    let mut total = 0.0;
    for (octave, (scale, weight)) in [(1.0, 1.0), (0.43, 0.5)].into_iter().enumerate() {
        let cell = cell_mm * scale;
        let px_per_cell = cell / px_mm;
        let fade = ((px_per_cell - 1.0) / 2.0).clamp(0.0, 1.0);
        if fade <= 0.0 {
            continue;
        }
        let fade = fade * fade * (3.0 - 2.0 * fade);
        total += weight
            * fade
            * value_noise(
                seed,
                stream * 4 + octave as u32,
                rx / (cell * stretch),
                ry / cell,
            );
    }
    total / 1.12
}

/// The paper's tooth: two value-noise lattices at slightly different angles and scales,
/// so no square grid shows, with the fibres still running along the sheet.
fn paper_field(seed: u64, x_mm: f64, y_mm: f64, paper: &Paper, px_mm: f64) -> f64 {
    let a = texture_field(
        seed,
        1,
        x_mm,
        y_mm,
        paper.tooth_mm,
        paper.stretch,
        0.23,
        px_mm,
    );
    let b = texture_field(
        seed,
        10,
        x_mm,
        y_mm,
        paper.tooth_mm * 0.77,
        paper.stretch,
        -0.31,
        px_mm,
    );
    0.75 * (a + b)
}

/// A smooth one-sided ramp: `x` well above 0, 0 at and below 0, rounded over ±0.1 so
/// there is no hard corner.
fn soft_positive(x: f64) -> f64 {
    (0.5 * (x + (x * x + 0.01).sqrt()) - 0.05).max(0.0)
}

fn smoothstep(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Render a print of `scene`.
pub fn render(scene: &SceneImage, print: &Print, settings: &Settings) -> Rendered {
    let (w, h) = scene.dimensions();
    let region = settings.region.unwrap_or(Region {
        origin: [0, 0],
        frame: [w, h],
    });
    let frame_w = region.frame[0].max(1) as f64;
    let frame_h = region.frame[1].max(1) as f64;
    let px_mm = settings.geometry.pixel_pitch_um() / 1000.0;
    let (ox, oy) = (f64::from(region.origin[0]), f64::from(region.origin[1]));

    // 1. Plate exposure: the plate's colour sensitivity, then the soft-focus lens in light.
    let weights = print.plate.weights.map(|k| k as f32);
    let mut exposure = match scene {
        SceneImage::Mono { y } => y.clone(),
        SceneImage::Rgb { r, g, b } => {
            let data: Vec<f32> = r
                .data()
                .par_iter()
                .zip(g.data().par_iter())
                .zip(b.data().par_iter())
                .map(|((&r, &g), &b)| weights[0] * r + weights[1] * g + weights[2] * b)
                .collect();
            Plane::from_vec(w, h, data).expect("same size as the scene")
        }
    };
    let lens = settings.lens;
    if lens.softness > 0.0 {
        let glow = blur::gaussian_blur_wide(&exposure, lens.halo * frame_w);
        let k = lens.softness.clamp(0.0, 1.0) as f32;
        exposure
            .data_mut()
            .par_iter_mut()
            .zip(glow.data().par_iter())
            .for_each(|(e, &g)| *e = (1.0 - k) * *e + k * g);
    }

    // 2. The negative, as transmittance of the printing light.
    let mut light = exposure;
    light.data_mut().par_iter_mut().for_each(|e| {
        let x = (f64::from(*e).max(1e-7) / GREY).log10();
        *e = 10f64.powf(-print.negative_density(x + print.ev_log)) as f32;
    });

    // 3. Print diffusion: some of the light through the negative spreads sideways.
    let hand = settings.hand;
    if hand.diffusion > 0.0 {
        let spread = blur::gaussian_blur_wide(&light, hand.diffusion_size * frame_w);
        let k = hand.diffusion.clamp(0.0, 1.0) as f32;
        light
            .data_mut()
            .par_iter_mut()
            .zip(spread.data().par_iter())
            .for_each(|(t, &s)| *t = (1.0 - k) * *t + k * s);
    }

    // 4. The print: timing, edge burning, the process's curves, textures and border.
    let seed = settings.seed;
    let paper = print.paper;
    let process = print.process;
    let paper_amp = paper.texture * settings.texture.max(0.0);
    let work = print.working;
    let strength = work.strength * hand.unevenness.max(0.0);
    let mark_mm = if work.size_mm > 0.0 {
        work.size_mm
    } else {
        paper.tooth_mm
    };
    let border_mm = hand.border.max(0.0) * frame_w * px_mm;
    let (frame_w_mm, frame_h_mm) = (frame_w * px_mm, frame_h * px_mm);
    let burn = hand.burn * LOG10_2;
    let rows: Vec<[Vec<f32>; 3]> = (0..h)
        .into_par_iter()
        .map(|y| {
            let mut out = [vec![0f32; w], vec![0f32; w], vec![0f32; w]];
            let fy = oy + y as f64 + 0.5;
            let y_mm = fy * px_mm;
            let v = fy / frame_h - 0.5;
            for x in 0..w {
                let fx = ox + x as f64 + 0.5;
                let x_mm = fx * px_mm;
                let u = fx / frame_w - 0.5;
                let mut hp = print.light + f64::from(light.get(x, y)).max(1e-9).log10();
                if burn != 0.0 {
                    // 0 at the centre, 1 in the corners.
                    let r = ((u * u + v * v) * 2.0).sqrt();
                    hp += burn * ((r - 0.3) / 0.7).max(0.0).powf(1.6);
                }
                let mut d = print.density(hp);
                let paper_n = if paper_amp > 0.0 || strength > 0.0 {
                    paper_field(seed, x_mm, y_mm, &paper, px_mm)
                } else {
                    0.0
                };
                let mut m = (1.0 + 0.1 * paper_amp * paper_n).max(0.0);
                if strength > 0.0 {
                    let field = |stream, stretch, angle| {
                        texture_field(seed, stream, x_mm, y_mm, mark_mm, stretch, angle, px_mm)
                    };
                    // Two lattices at different angles and scales, so no grid shows.
                    let field2 = |stream: u32, stretch, angle: f64| {
                        let b = texture_field(
                            seed,
                            stream + 20,
                            x_mm,
                            y_mm,
                            mark_mm * 0.77,
                            stretch,
                            angle - 0.55,
                            px_mm,
                        );
                        0.75 * (field(stream, stretch, angle) + b)
                    };
                    let marks = match work.marks {
                        Marks::Fibre => paper_n,
                        // Two sets of sweeps crossing over the area.
                        Marks::CrossHatch => 0.65 * (field(2, 5.0, 0.6) + field(7, 5.0, -0.7)),
                        Marks::Pools => field2(8, 1.2, 0.3),
                        Marks::Stipple => {
                            let n = field2(3, paper.stretch.min(2.0), 0.2);
                            n * n.abs()
                        }
                        Marks::SoftStipple => 0.8 * field2(3, paper.stretch.min(2.0), 0.2),
                        Marks::Aquatint => field2(4, 1.0, 0.1),
                        // Areas brought out with the brush, blending softly into the rest,
                        // which is held back. Never negative: development is only held back.
                        Marks::Wash => 1.4 * smoothstep(-0.9, 1.3, field2(9, 1.5, 0.4)),
                    };
                    let n = (marks + work.grain * paper_n).clamp(-2.5, 2.5);
                    // Shadows are hard to lift.
                    let tone = 1.0 - work.spare_shadows * smoothstep(0.15, 1.2, d[1]);
                    let c = strength * tone * n;
                    // Lifting takes the soft top of the image, at most LIFTABLE of (green)
                    // density however dense it is; darkening and lightening alike is a share.
                    let liftable = LIFTABLE.min(d[1]) / d[1].max(1e-9);
                    m *= (1.0
                        - 0.12 * (1.0 - work.lift) * c
                        - 0.3 * work.lift * soft_positive(c) * liftable)
                        .max(0.0);
                }
                if border_mm > 0.0 {
                    let across = x_mm.min(frame_w_mm - x_mm);
                    let down = y_mm.min(frame_h_mm - y_mm);
                    let edge = across.min(down);
                    // Brush strokes run along each edge, blended where two edges meet so the
                    // corners show no seam.
                    let cell = (border_mm / 4.0).max(0.5);
                    let rag_x = texture_field(seed, 5, x_mm, y_mm, cell, 4.0, 0.0, px_mm);
                    let rag_y = texture_field(
                        seed,
                        6,
                        x_mm,
                        y_mm,
                        cell,
                        4.0,
                        std::f64::consts::FRAC_PI_2,
                        px_mm,
                    );
                    let w = smoothstep(-border_mm, border_mm, down - across);
                    let rag = rag_x + (rag_y - rag_x) * w;
                    let reach = edge + 0.25 * border_mm * rag;
                    m *= smoothstep(0.7 * border_mm, border_mm, reach);
                }
                for c in &mut d {
                    *c *= m;
                }
                for (row, d) in out.iter_mut().zip(d) {
                    row[x] = (d as f32).max(0.0);
                }
            }
            out
        })
        .collect();
    let mut density = [0usize, 1, 2].map(|c| {
        let mut data = Vec::with_capacity(w * h);
        for row in &rows {
            data.extend_from_slice(&row[c]);
        }
        Plane::from_vec(w, h, data).expect("rows of the scene's width")
    });
    drop(rows);

    // 5. The image sinks into the paper's fibres, and runs if the working lets it.
    let sink_px = process.sink_mm.hypot(work.run_mm) / px_mm;
    if sink_px > 0.3 {
        density = density.map(|p| blur::gaussian_blur(&p, sink_px));
    }

    // 6. Light reflected off the paper through the image.
    let white = paper.base.iter().copied().fold(0.0, f64::max);
    let base = paper.base.map(|b| (b / white) as f32);
    let image = [0usize, 1, 2].map(|c| {
        let mut p = density[c].clone();
        p.data_mut().par_iter_mut().enumerate().for_each(|(i, d)| {
            let (x, y) = (i % w, i / w);
            let surface = if paper_amp > 0.0 {
                let x_mm = (ox + x as f64 + 0.5) * px_mm;
                let y_mm = (oy + y as f64 + 0.5) * px_mm;
                1.0 + 0.02 * paper_amp * paper_field(seed, x_mm, y_mm, &paper, px_mm)
            } else {
                1.0
            };
            *d = base[c] * surface as f32 * 10f32.powf(-*d);
        });
        p
    });
    Rendered { image }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(geometry: FilmGeometry) -> Settings {
        Settings {
            seed: 1,
            geometry,
            ev_compensation: 0.0,
            lens: Lens::default(),
            negative_contrast: 1.0,
            print_exposure: 0.0,
            coats: 0,
            texture: 1.0,
            hand: HandWork::default(),
            region: None,
        }
    }

    fn print_for(id: &str, s: &Settings) -> Print {
        let p = process(id).unwrap();
        Print::new(
            p,
            p.colour(""),
            p.working(""),
            paper(p.default_paper).unwrap(),
            plate("orthochromatic").unwrap(),
            s,
        )
    }

    fn geometry(w: usize, h: usize) -> FilmGeometry {
        FilmGeometry::from_frame_width(203.0, w, h).unwrap()
    }

    #[test]
    fn grey_prints_as_a_mid_tone_on_every_process() {
        let s = settings(geometry(64, 48));
        for p in PROCESSES {
            let print = print_for(p.id, &s);
            let d = print.green_density(print.print_h(0.0));
            assert!((0.3..0.75).contains(&d), "{}: grey at density {d}", p.id);
        }
    }

    #[test]
    fn tone_curves_rise_from_paper_white_to_the_process_maximum() {
        let s = settings(geometry(64, 48));
        for p in PROCESSES {
            let curve = print_for(p.id, &s).tone_curve(-6.0, 6.0, 121);
            // Brighter scene → lighter print (less density), never crossing.
            assert!(
                curve.windows(2).all(|w| w[1].1 <= w[0].1 + 1e-12),
                "{}",
                p.id
            );
            let (shadow, highlight) = (curve[0].1, curve[120].1);
            assert!(shadow > 0.8, "{}: deepest shadow {shadow}", p.id);
            assert!(
                highlight < 0.12,
                "{}: brightest highlight {highlight}",
                p.id
            );
        }
    }

    #[test]
    fn more_gum_coats_extend_the_scale_and_deepen_the_shadows() {
        let mut s = settings(geometry(64, 48));
        s.coats = 1;
        let one = print_for("gum", &s);
        s.coats = 3;
        let three = print_for("gum", &s);
        assert!(three.print_range() > one.print_range() * 2.0);
        assert!(three.green_density(10.0) > 2.5 * one.green_density(10.0));
    }

    #[test]
    fn cyanotype_is_blue_and_salt_is_warm() {
        let s = settings(geometry(64, 48));
        let blue = print_for("cyanotype", &s).colour_at(0.0);
        assert!(blue[2] > blue[1] && blue[1] > blue[0], "{blue:?}");
        let salt = print_for("salt", &s).colour_at(0.0);
        assert!(salt[0] > salt[1] && salt[1] > salt[2], "{salt:?}");
    }

    #[test]
    fn plates_see_colour_differently() {
        // A pure red scene: the blue-sensitive plate barely sees it, so it prints dark.
        let red = SceneImage::Rgb {
            r: Plane::filled(32, 24, 0.5).unwrap(),
            g: Plane::filled(32, 24, 0.0).unwrap(),
            b: Plane::filled(32, 24, 0.0).unwrap(),
        };
        let s = Settings {
            texture: 0.0,
            ..settings(geometry(32, 24))
        };
        let p = process("platinum").unwrap();
        let mean = |plate_id: &str| {
            let print = Print::new(
                p,
                p.colour(""),
                p.working(""),
                paper("bristol").unwrap(),
                plate(plate_id).unwrap(),
                &s,
            );
            let out = render(&red, &print, &s);
            out.image[1].data().iter().sum::<f32>() / out.image[1].data().len() as f32
        };
        assert!(mean("blue-sensitive") < 0.5 * mean("panchromatic"));
    }

    #[test]
    fn soft_focus_glows_into_the_shadows() {
        // A bright bar on a dark ground: the lens's glow lightens the ground beside it.
        let plane = Plane::from_fn(
            96,
            32,
            |x, _| if (44..52).contains(&x) { 4.0 } else { 0.02 },
        )
        .unwrap();
        let scene = SceneImage::Mono { y: plane };
        let mut s = Settings {
            texture: 0.0,
            ..settings(geometry(96, 32))
        };
        let near = |s: &Settings| {
            let print = print_for("platinum", s);
            render(&scene, &print, s).image[1].get(38, 16)
        };
        let sharp = near(&s);
        s.lens = Lens {
            softness: 0.5,
            halo: 0.05,
        };
        assert!(near(&s) > sharp * 1.2, "{} vs {sharp}", near(&s));
    }

    #[test]
    fn coated_border_leaves_bare_paper_at_the_edges() {
        let scene = SceneImage::Mono {
            y: Plane::filled(80, 60, 0.01).unwrap(),
        };
        let mut s = settings(geometry(80, 60));
        s.hand.border = 0.08;
        let print = print_for("cyanotype", &s);
        let out = render(&scene, &print, &s);
        let (edge, centre) = (out.image[1].get(0, 30), out.image[1].get(40, 30));
        assert!(edge > 0.8, "edge {edge}");
        assert!(centre < 0.2, "centre {centre}");
    }

    /// Print a flat tone `stops` from metered grey with and without the working's marks,
    /// on a smooth paper; returns (worked, unworked) green values. Flat tones put every
    /// tone under the same marks, so tones can be compared.
    fn worked_flat(id: &str, working: &str, stops: f32) -> (Vec<f32>, Vec<f32>) {
        let (w, h) = (240, 160);
        let scene = SceneImage::Mono {
            y: Plane::filled(w, h, GREY as f32 * 2f32.powf(stops)).unwrap(),
        };
        let mut s = Settings {
            texture: 0.0,
            ..settings(FilmGeometry::from_frame_width(203.0, w, h).unwrap())
        };
        let p = process(id).unwrap();
        let run = |s: &Settings| {
            let print = Print::new(
                p,
                p.colour(""),
                p.working(working),
                paper("bristol").unwrap(),
                plate("orthochromatic").unwrap(),
                s,
            );
            render(&scene, &print, s).image[1].data().to_vec()
        };
        let worked = run(&s);
        s.hand.unevenness = 0.0;
        (worked, run(&s))
    }

    #[test]
    fn brushing_gum_and_glycerine_only_lighten_and_spare_the_shadows() {
        for (id, working) in [("gum", "brushed"), ("platinum", "glycerine")] {
            // Mean lightening as a share of the unworked reflectance.
            let lift = |stops| {
                let (worked, plain) = worked_flat(id, working, stops);
                assert!(
                    worked.iter().zip(&plain).all(|(a, b)| *a >= *b - 1e-6),
                    "{id} {working}: the marks only take image away"
                );
                let gain: f32 = worked.iter().zip(&plain).map(|(a, b)| a / b - 1.0).sum();
                gain / worked.len() as f32
            };
            let (shadows, mids) = (lift(-4.0), lift(0.0));
            assert!(mids > 0.01, "{id} {working}: mid-tones lightened by {mids}");
            assert!(
                shadows < 0.5 * mids,
                "{id} {working}: shadows {shadows} vs mid-tones {mids}"
            );
        }
    }

    #[test]
    fn soft_positive_is_zero_at_and_below_zero() {
        assert_eq!(soft_positive(0.0), 0.0);
        assert_eq!(soft_positive(-1.0), 0.0);
        assert!((soft_positive(2.0) - 2.0).abs() < 0.06);
    }

    #[test]
    fn workings_resolve_with_a_default() {
        for p in PROCESSES {
            assert_eq!(p.working("").id, p.workings[0].id, "{}", p.id);
            assert_eq!(p.working("nope").id, p.workings[0].id, "{}", p.id);
        }
        assert_eq!(process("gum").unwrap().working("running").run_mm, 0.25);
    }

    #[test]
    fn region_matches_the_whole_frame() {
        let (w, h) = (90, 60);
        let f = |x: usize, y: usize| 0.02 + (x + 2 * y) as f32 / 150.0;
        let scene = SceneImage::Mono {
            y: Plane::from_fn(w, h, f).unwrap(),
        };
        let mut s = settings(geometry(w, h));
        s.hand.burn = 1.0;
        s.hand.border = 0.05;
        let print = print_for("gum", &s);
        let full = render(&scene, &print, &s);
        let crop = SceneImage::Mono {
            y: Plane::from_fn(30, 20, |x, y| f(x + 40, y + 25)).unwrap(),
        };
        let mut sr = s;
        sr.geometry = FilmGeometry::from_frame_width(203.0 * 30.0 / 90.0, 30, 20).unwrap();
        sr.region = Some(Region {
            origin: [40, 25],
            frame: [w, h],
        });
        let part = render(
            &crop,
            &Print::new(
                print.process,
                print.colour,
                print.working,
                print.paper,
                print.plate,
                &sr,
            ),
            &sr,
        );
        for c in 0..3 {
            let (a, b) = (part.image[c].get(10, 8), full.image[c].get(50, 33));
            assert!((a - b).abs() < 1e-4, "channel {c}: {a} vs {b}");
        }
    }
}
