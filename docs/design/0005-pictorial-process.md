# Design 0005: the pictorial process

Status: implemented (unreleased). Decision P9 in the [decision log](../decisions.md).

A third process beside colour and black and white, for **Pictorialism** (roughly
1885–1915): photographs made to look made by hand. Its character came less from the film
than from what happened after it: soft-focus lenses, negatives developed to suit the
print, hand-coated papers, printing processes chosen for their colour and surface, and
work in the darkroom (burning, diffusion, brushwork). The process models those stages as
separate, physically motivated steps, in the same spirit as the other two.

## 1. Pipeline

```text
scene ─► plate sensitivity ─► soft-focus lens (in light) ─► log ─► negative
      ─► print light through the negative ─► print diffusion, edge burning
      ─► the process's curve(s) ─► image colour ─► the working's marks, paper texture,
         coated border ─► sinking into the fibres (and running) ─► reflected off the paper
```

| Stage | Model | Control |
|---|---|---|
| Plate | Weighted sum of the scene's linear R, G, B (weights sum to 1, so grey is grey) | **Plate**: blue-sensitive, orthochromatic, panchromatic |
| Lens | `E' = (1 − k)·E + k·blur(E, σ)` on light: a sharp core with a glow, so highlights spread into shadows | **Softness** `k`, **Glow size** `σ` (share of frame width) |
| Negative | Density `D = fog + γ·[sp(x + 1.5) − 0.6·sp(x − 1.4)]` against scene log exposure, `sp` a soft ramp (toe, long line, gentle shoulder) | **Contrast**: γ relative to a negative *made for the process* |
| Print light | `h = P + log10 T`, `T = 10^−D`; `P` solved so metered grey prints at density 0.7 (capped at half a short process's maximum) | **Print exposure** (stops, + darker) |
| Diffusion | `T' = (1 − a)·T + a·blur(T, σ)` before the print curve: thin (shadow) areas spread dark into highlights, the opposite of the lens | **Diffusion**, **Diffusion size** |
| Burning | `+burn·log10 2·max(0, (r − 0.3)/0.7)^1.6`, `r` 0 at centre, 1 in the corners | **Burn edges** (stops) |
| Print curve | Density `dmax/scale·[sp(h, toe) − sp(h − scale, shoulder)]` above paper: a line `scale` long rising to `dmax` | **Process** |
| Gum coats | Short-scale coats summed, coat `i` given `0.7·i·scale` less exposure, so later coats add density only in the shadows | **Gum coats** (1–4) |
| Colour | Each channel's density = green density × the substance's relative absorption | **Colour** (developer, toner, pigment, ink) |
| Paper | Value noise on a millimetre lattice of the print (two rotated lattices, so no grid shows) modulating density slightly, plus surface shading | **Paper**, **Texture** |
| Working | How the print was developed and worked (§3): marks (cross-hatched sweeps, pools, stipple, aquatint, wash regions, coating along the fibres); a share that only *lifts* pigment, capped at the soft top 0.8 of density; sparing of the shadows; coupling to the paper grain; running (a small blur) | **Working**, **Brushwork** |
| Border | Coverage falls to bare paper within a ragged band at the edges; strokes run along each edge | **Coated border** |
| Sink | Small Gaussian on density (platinum and salt sink into the fibres; gum and carbon sit on top) | (per process) |

**The negative is made for the print** (Q2). Platinum and salt want dense, contrasty
negatives with a long density range; one gum coat wants a thin one. γ is chosen so a
normal scene (zone I to VIII, 2.1 in log) fills the process's exposure scale, the way
printers developed (or made enlarged negatives) to suit their process. Contrast is a
multiplier on that.

**Exposure changes character, not brightness** (Q3): the print is timed for the scene's
grey as exposed, so more plate exposure lifts the shadows off the toe and less leaves
them empty, as with colour negatives (C5).

**Textures are keyed on millimetres of the print** (Q4), not pixels, so the preview,
1:1 crops and the export show the same sheet. Octaves finer than about two pixels fade
out (a pixel averages them), so a small preview does not alias.

Output is display-linear Rec.709, 1.0 = the brightest channel of the bare paper, so a
cream paper looks cream, not grey. Export is colour (TIFF 16, PNG 16, JPEG).

## 2. Decisions

| # | Decision | Rationale |
|---|---|---|
| Q1 | **A third process with its own engine crate (`pictorial-print`) and `Style::Pictorial`**, not black-and-white styles with extra controls. | Pictorial printing has stages black and white lacks (lens glow, process colour, gum coats, paper texture, hand work) and lacks some it has (developer chemistry, measured paper grades). Its output is colour. A separate process keeps the black-and-white model and its calibrations untouched (U1). |
| Q2 | **The negative is fitted to the process**; Contrast is relative to that. | Printers matched negatives to the process; without it, a long-scale process would print every photo flat and a gum coat would print it soot and chalk. |
| Q3 | **Plate exposure changes character, not brightness.** | As colour C5: printing by inspection compensates for plate density. |
| Q4 | **Textures in millimetres of the print**, with octaves under ~2 px faded. | Same sheet in preview, detail and export; no aliasing in small previews. |
| Q5 | **Everything is illustrative.** Curve shapes and colours follow the qualitative record of each process; the numbers are chosen by eye and labelled so in the app, the CLI and export recipes. | There is no published sensitometry for most of these processes that the app could fit, and hand-made prints vary widely by printer. |
| Q6 | **Photographer presets are interpretations of the look**, documented in [research/pictorialist-presets.md](../research/pictorialist-presets.md) with what is and isn't recorded. | As the black-and-white "inspired by" presets: no claim to reproduce anyone's materials. |
| Q7 | **No film grain or film compression** in this process. | Plates were contact printed at their own size, so plate grain is invisible next to the paper's texture; the soft-focus lens and diffusion already shape the highlights. |
| Q8 | **Hand work follows the recorded practice, as a per-process Working.** Brushed gum *lifts* pigment (never adds it), mostly in highlights and mid-tones, in cross-hatched sweeps over areas and by abrading the tips of the paper grain; lifting takes at most the soft top of the image (0.8 density), so shadows stay hard to lift. Floated gum clears evenly with the grain showing; running gum pools and softens. Platinum is tray developed or brought out under glycerine in broad soft regions (a wash drawing). Bromoil is inked hard (granular stipple) or soft (finer, misty). Marks never follow the picture's forms. | The research (§3 sources) describes area-by-area work driven by tone and paper grain, cross-hatched marks, and shadows that resist lifting; the first model's symmetric diagonal streaks darkened as often as they lightened and took most pigment from the shadows. Following forms would need local masks (§4). |

## 3. Workings

From the research in [research/pictorialist-presets.md](../research/pictorialist-presets.md)
(period manuals, Camera Work and modern manuals); numbers chosen by eye.

| Process | Workings (first is the default) |
|---|---|
| Platinum, palladium | Tray developed (Evans's unmanipulated print); Glycerine, brushed (Keiley and Stieglitz, 1900) |
| Gum, gum over platinum | Brushed (sponge, soft brush or water jet under water); Floated ("automatic development"); Running (Demachy's controlled running) |
| Bromoil | Hard ink (stag's-foot stipple); Soft ink (thinned with oil, pounded in) |
| Photogravure | Aquatint |
| Salt, cyanotype, Van Dyke, carbon | Tray developed |

## 4. Processes, papers, plates

Processes (`crates/pictorial-print/src/stock.rs`): platinum, palladium, salt print,
cyanotype, Van Dyke brown, gum bichromate (coats), gum over platinum, carbon, bromoil,
photogravure. Papers: smooth rag, writing paper, watercolour (cold press, rough),
Japanese tissue, smooth Bristol. Plates: blue-sensitive, orthochromatic, panchromatic.
Formats are plate sizes (4×5 to 11×14 in), contact printed.

## 5. Not modelled (yet)

- Local work by area (masks): dodging and burning, gum lightened in one sky or wall,
  glycerine brought out on chosen areas, bromoil's sketch technique and margins worked
  inward. The workings place their marks by tone and paper, not by the picture's areas.
- Gum redevelopment after drying (hard lines, "scrapy" effects), local second coats, and
  coats in register over different negatives.
- Soft-focus lens aperture and diffusion positions (stopping down shrinks the halo); the
  Softness control stands for both.
- Multiple gum pigments in one print (tri-colour gum), and gum coats in register over
  different negatives.
- Hand-worked negatives (pencil, etching and dye defining forms; retouched skies) and
  paper negatives (calotype).
- Solarisation of grossly overexposed plates; printing-out vs developing-out differences
  beyond the curve shape.
- Measured data. If sensitometry for a process is found, it can replace a curve's numbers
  without changing the model.
