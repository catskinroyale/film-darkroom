//! Background rendering.
//!
//! One render thread owns the opened image and serves jobs in priority order:
//! load, preview, detail (1:1) view, then style-gallery tiles. Newer requests of the
//! same kind replace older ones, so dragging a slider never builds a queue.
//! Exports run on their own threads so they never block previews.
//!
//! Every job carries the image's adjustments (exposure, white balance, …) and its
//! style; the film format and enlargement come from the style, so grain and edge
//! effects are scaled to the film area each pixel covers.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

use eframe::egui;
use fd_core::SceneImage;
use fd_profiles::{ExportRecord, Output, Rendered, Style};
use fd_raw::RawAdjust;

use crate::export::{Conflict, Format, resolve_conflict};
use crate::source::Source;

/// Long edge of style-gallery tiles.
pub const TILE_EDGE: usize = 480;
/// Pixel rectangle `(x, y, width, height)` of a crop of `size` (width, height) pixels
/// centred on `centre` (0–1 across the image), moved inwards where it would cross an edge.
pub fn detail_rect(
    w: usize,
    h: usize,
    centre: [f32; 2],
    size: [usize; 2],
) -> (usize, usize, usize, usize) {
    let (cw, ch) = (size[0].clamp(1, w), size[1].clamp(1, h));
    let cx = (centre[0].clamp(0.0, 1.0) * w as f32).round() as usize;
    let cy = (centre[1].clamp(0.0, 1.0) * h as f32).round() as usize;
    let x = cx.saturating_sub(cw / 2).min(w - cw);
    let y = cy.saturating_sub(ch / 2).min(h - ch);
    (x, y, cw, ch)
}

/// Where a full-resolution crop is shown: the Detail window, or the main view at 100 %.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CropView {
    Detail,
    Main,
}

pub enum Job {
    Load {
        generation: u64,
        path: PathBuf,
    },
    /// Render the preview with its long edge at most `edge` pixels.
    Preview {
        generation: u64,
        style: Style,
        adjust: RawAdjust,
        edge: usize,
    },
    /// A full-resolution crop for the Detail window or the zoomed main view.
    Detail {
        view: CropView,
        generation: u64,
        style: Style,
        adjust: RawAdjust,
        centre: [f32; 2],
        /// Crop size in image pixels, width and height (smaller = more magnified).
        crop_px: [usize; 2],
    },
    /// Gallery previews: each style with its index in the style list.
    Tiles {
        generation: u64,
        styles: Vec<(usize, Style)>,
        adjust: RawAdjust,
    },
}

pub enum Msg {
    Loaded {
        generation: u64,
        source: Arc<Source>,
    },
    LoadFailed {
        generation: u64,
        error: String,
    },
    Preview {
        generation: u64,
        image: egui::ColorImage,
        /// The adjusted colour image, sent when the adjustments or size changed.
        original: Option<egui::ColorImage>,
        millis: u128,
    },
    Detail {
        view: CropView,
        generation: u64,
        image: egui::ColorImage,
        /// The same crop before the film, for side-by-side comparison.
        original: egui::ColorImage,
        /// The crop's area as fractions of the image: `[x0, y0, x1, y1]`.
        area: [f32; 4],
        /// The developed image's full size in pixels.
        full: [usize; 2],
    },
    Tile {
        generation: u64,
        index: usize,
        image: egui::ColorImage,
    },
    TileFailed {
        generation: u64,
        index: usize,
    },
    RenderFailed {
        error: String,
    },
    Thumb {
        path: PathBuf,
        image: egui::ColorImage,
    },
    Exported {
        /// The file written.
        tiff: PathBuf,
        millis: u128,
    },
    ExportFailed {
        error: String,
    },
}

/// The opened image and scenes derived from it, each cached with the settings it was
/// made for.
struct Current {
    full: Arc<Source>,
    /// Reduced copy for previews, and the edge it was made for.
    preview_source: Option<(usize, Source)>,
    /// Adjusted preview scene, keyed by edge and adjustments.
    preview_scene: Option<(usize, RawAdjust, SceneImage)>,
    tile_source: Source,
    tile_scene: Option<(RawAdjust, SceneImage)>,
    /// Adjusted full-resolution scene for the detail view.
    full_scene: Option<(RawAdjust, SceneImage)>,
}

impl Current {
    fn new(full: Arc<Source>) -> Self {
        let tile_source = full.downscaled(TILE_EDGE);
        Self {
            full,
            preview_source: None,
            preview_scene: None,
            tile_source,
            tile_scene: None,
            full_scene: None,
        }
    }

    /// The adjusted preview scene and whether it was just (re)made.
    fn preview(&mut self, edge: usize, adjust: &RawAdjust) -> (&SceneImage, bool) {
        if self.preview_source.as_ref().is_none_or(|(e, _)| *e != edge) {
            self.preview_source = Some((edge, self.full.downscaled(edge)));
        }
        let fresh = self
            .preview_scene
            .as_ref()
            .is_none_or(|(e, a, _)| *e != edge || a != adjust);
        if fresh {
            let source = &self.preview_source.as_ref().expect("just set").1;
            self.preview_scene = Some((edge, *adjust, source.develop(adjust)));
        }
        (&self.preview_scene.as_ref().expect("just set").2, fresh)
    }

    fn tile(&mut self, adjust: &RawAdjust) -> &SceneImage {
        if self.tile_scene.as_ref().is_none_or(|(a, _)| a != adjust) {
            self.tile_scene = Some((*adjust, self.tile_source.develop(adjust)));
        }
        &self.tile_scene.as_ref().expect("just set").1
    }

    fn full(&mut self, adjust: &RawAdjust) -> &SceneImage {
        if self.full_scene.as_ref().is_none_or(|(a, _)| a != adjust) {
            self.full_scene = Some((*adjust, self.full.develop(adjust)));
        }
        &self.full_scene.as_ref().expect("just set").1
    }
}

type DetailJob = (CropView, u64, Style, RawAdjust, [f32; 2], [usize; 2]);

#[derive(Default)]
struct Pending {
    load: Option<(u64, PathBuf)>,
    preview: Option<(u64, Style, RawAdjust, usize)>,
    detail: Option<DetailJob>,
    /// The zoomed main view's crop (renders after the Detail window's).
    main: Option<DetailJob>,
    tiles: VecDeque<(u64, usize, Style, RawAdjust)>,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.load.is_none()
            && self.preview.is_none()
            && self.detail.is_none()
            && self.main.is_none()
            && self.tiles.is_empty()
    }

    fn push(&mut self, job: Job) {
        match job {
            Job::Load { generation, path } => {
                self.load = Some((generation, path));
                self.detail = None;
                self.main = None;
                self.tiles.clear();
            }
            Job::Preview {
                generation,
                style,
                adjust,
                edge,
            } => self.preview = Some((generation, style, adjust, edge)),
            Job::Detail {
                view,
                generation,
                style,
                adjust,
                centre,
                crop_px,
            } => {
                let job = Some((view, generation, style, adjust, centre, crop_px));
                match view {
                    CropView::Detail => self.detail = job,
                    CropView::Main => self.main = job,
                }
            }
            Job::Tiles {
                generation,
                styles,
                adjust,
            } => {
                self.tiles = styles
                    .into_iter()
                    .map(|(i, s)| (generation, i, s, adjust))
                    .collect();
            }
        }
    }
}

/// A rendered print or slide for the screen.
fn output_image(rendered: Rendered) -> egui::ColorImage {
    match rendered.into_output() {
        Output::Grey(plane) => egui::ColorImage::from_gray(
            [plane.width(), plane.height()],
            &fd_io::plane_to_srgb_gray8(&plane),
        ),
        Output::Rgb(rgb) => {
            let (w, h, px) = fd_io::rgb_to_srgb_rgba(&rgb);
            egui::ColorImage::from_rgba_unmultiplied([w, h], &px)
        }
    }
}

fn colour_image(scene: &SceneImage) -> egui::ColorImage {
    let (w, h, px) = fd_io::scene_to_srgb_rgba(scene);
    egui::ColorImage::from_rgba_unmultiplied([w, h], &px)
}

/// Render `scene`, which shows the whole frame `style` describes.
fn render_whole(scene: &SceneImage, style: &Style) -> Result<Rendered, String> {
    fd_profiles::render(scene, style, style.frame_width_mm()).map_err(|e| e.to_string())
}

pub fn spawn_renderer(rx: Receiver<Job>, tx: Sender<Msg>, ctx: egui::Context) {
    std::thread::Builder::new()
        .name("renderer".into())
        .spawn(move || {
            let mut current: Option<Current> = None;
            let mut pending = Pending::default();
            loop {
                if pending.is_empty() {
                    match rx.recv() {
                        Ok(job) => pending.push(job),
                        Err(_) => return,
                    }
                }
                while let Ok(job) = rx.try_recv() {
                    pending.push(job);
                }

                let msg = if let Some((generation, path)) = pending.load.take() {
                    match Source::open(&path) {
                        Ok(source) => {
                            let source = Arc::new(source);
                            current = Some(Current::new(source.clone()));
                            Msg::Loaded { generation, source }
                        }
                        Err(error) => {
                            current = None;
                            Msg::LoadFailed { generation, error }
                        }
                    }
                // The detail goes before the preview: it is a small crop, and while it is
                // open it is what the user is fine-tuning against.
                } else if let Some((view, generation, style, adjust, centre, crop_px)) =
                    pending.detail.take().or_else(|| pending.main.take())
                {
                    let Some(cur) = current.as_mut() else {
                        continue;
                    };
                    let full = cur.full(&adjust);
                    let (w, h) = full.dimensions();
                    let (x, y, cw, ch) = detail_rect(w, h, centre, crop_px);
                    let crop = fd_io::crop(full, x, y, cw, ch);
                    let area = [
                        x as f32 / w as f32,
                        y as f32 / h as f32,
                        (x + cw) as f32 / w as f32,
                        (y + ch) as f32 / h as f32,
                    ];
                    // The crop spans its share of the frame, so grain and edge effects
                    // are rendered at the full-resolution scale, and its grain is keyed on
                    // its place in the frame: the export's grain, moving with the image.
                    let crop_mm = style.frame_width_mm() * crop.dimensions().0 as f64 / w as f64;
                    let origin = [x as u32, y as u32];
                    match fd_profiles::render_region(&crop, &style, crop_mm, origin, [w, h]) {
                        Ok(r) => Msg::Detail {
                            view,
                            generation,
                            image: output_image(r),
                            original: colour_image(&crop),
                            area,
                            full: [w, h],
                        },
                        Err(e) => Msg::RenderFailed {
                            error: e.to_string(),
                        },
                    }
                } else if let Some((generation, style, adjust, edge)) = pending.preview.take() {
                    let Some(cur) = current.as_mut() else {
                        continue;
                    };
                    let start = Instant::now();
                    let (scene, fresh) = cur.preview(edge, &adjust);
                    let original = fresh.then(|| colour_image(scene));
                    match render_whole(scene, &style) {
                        Ok(r) => Msg::Preview {
                            generation,
                            image: output_image(r),
                            original,
                            millis: start.elapsed().as_millis(),
                        },
                        Err(error) => Msg::RenderFailed { error },
                    }
                } else if let Some((generation, index, style, adjust)) = pending.tiles.pop_front() {
                    let Some(cur) = current.as_mut() else {
                        continue;
                    };
                    match render_whole(cur.tile(&adjust), &style) {
                        Ok(r) => Msg::Tile {
                            generation,
                            index,
                            image: output_image(r),
                        },
                        Err(_) => Msg::TileFailed { generation, index },
                    }
                } else {
                    continue;
                };
                if tx.send(msg).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        })
        .expect("spawn render thread");
}

/// Everything one export needs; the file name is already resolved from the template.
pub struct ExportJob {
    pub source: Arc<Source>,
    pub source_path: PathBuf,
    pub style: Style,
    pub adjust: RawAdjust,
    /// Output path before the conflict policy is applied.
    pub target: PathBuf,
    pub format: Format,
    pub jpeg_quality: u8,
    pub conflict: Conflict,
    pub long_edge: Option<u32>,
    pub write_recipe: bool,
}

/// The recipe sits next to the image as `<file name>.json` (`print.jpg.json`), so a
/// JPEG and a TIFF of the same name keep separate recipes.
pub fn recipe_path(image: &std::path::Path) -> PathBuf {
    let mut name = image.file_name().unwrap_or_default().to_os_string();
    name.push(".json");
    image.with_file_name(name)
}

/// Metadata for an export: the source's EXIF (camera, lens, exposure, dates, GPS,
/// artist, copyright), this application as Software, and the recipe as a comment.
fn export_metadata(job: &ExportJob) -> fd_io::ExportMetadata {
    let comment = match &job.style {
        fd_profiles::Style::Mono(s) => {
            let process = s.processing();
            format!(
                "{}: {} in {}, EI {:.0}, {:.2} min at {:.1} C, {}, paper grade {:.1}",
                s.name,
                fd_profiles::mono::film_label(&s.film),
                fd_profiles::mono::developer_label(&s.developer),
                s.exposure_index,
                process.time_min,
                process.temperature_c,
                s.development.agitation.label().to_lowercase(),
                s.print.grade,
            )
        }
        fd_profiles::Style::Colour(s) => {
            let print = if s.is_slide() {
                "viewed as a slide".to_string()
            } else {
                format!("printed on {}", fd_profiles::colour::print_label(&s.print))
            };
            let p = &s.printing;
            format!(
                "{}: {} {print}, exposure {:+.1} EV, push {:+.0}, print {:+.2} stops, colour R{:+.0} G{:+.0} B{:+.0} points",
                s.name,
                fd_profiles::colour::film_label(&s.film),
                s.ev_compensation,
                s.push,
                p.exposure_stops,
                p.red,
                p.green,
                p.blue,
            )
        }
        fd_profiles::Style::Pictorial(s) => {
            use fd_profiles::pictorial::{paper_label, plate_label, process_label};
            let coats = s
                .process_spec()
                .ok()
                .filter(|p| p.has_coats())
                .map(|p| {
                    let n = if s.coats == 0 {
                        p.default_coats()
                    } else {
                        s.coats
                    };
                    format!(" ({n} coats)")
                })
                .unwrap_or_default();
            format!(
                "{}: {} on {}{coats}, {}, soft focus {:.0}%, negative contrast {:.2}x, print {:+.2} stops, edges burnt {:+.1} stops",
                s.name,
                process_label(&s.print),
                paper_label(&s.paper),
                plate_label(&s.plate),
                s.lens.softness * 100.0,
                s.negative_contrast,
                s.print_exposure,
                s.hand.burn,
            )
        }
    };
    fd_io::ExportMetadata {
        exif: fd_io::read_exif(&job.source_path),
        software: format!("Film Darkroom {}", env!("CARGO_PKG_VERSION")),
        comment: Some(comment),
    }
}

/// Develop and render at full resolution, then write the image (and its JSON recipe).
pub fn spawn_export(job: ExportJob, tx: Sender<Msg>, ctx: egui::Context) {
    std::thread::Builder::new()
        .name("export".into())
        .spawn(move || {
            let start = Instant::now();
            let result = (|| -> Result<PathBuf, String> {
                if let Some(dir) = job.target.parent() {
                    std::fs::create_dir_all(dir)
                        .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
                }
                let scene = job.source.develop(&job.adjust);
                let rendered = render_whole(&scene, &job.style)?;
                drop(scene);
                let mut record = ExportRecord::new(
                    job.source_path.display().to_string(),
                    &job.style,
                    job.style.frame_width_mm(),
                    &rendered,
                );
                let path = resolve_conflict(job.target.clone(), job.conflict);
                let meta = export_metadata(&job);
                let edge = job.long_edge.map(|e| e as usize);
                match rendered.into_output() {
                    Output::Grey(print) => {
                        let print = match edge {
                            Some(edge) => fd_io::resize_long_edge(&print, edge),
                            None => print,
                        };
                        match job.format {
                            Format::Jpeg => {
                                fd_io::save_grey_jpeg(&print, &path, job.jpeg_quality, &meta)
                            }
                            Format::Png16 => fd_io::save_grey_png16(&print, &path, &meta),
                            Format::Tiff16 | Format::SameAsOriginal => {
                                fd_io::save_grey_tiff16(&print, &path, &meta)
                            }
                        }
                    }
                    Output::Rgb(print) => {
                        let print = match edge {
                            Some(edge) => fd_io::resize_rgb_long_edge(&print, edge),
                            None => print,
                        };
                        match job.format {
                            Format::Jpeg => {
                                fd_io::save_jpeg(&print, &path, job.jpeg_quality, &meta)
                            }
                            Format::Png16 => fd_io::save_png16(&print, &path, &meta),
                            Format::Tiff16 | Format::SameAsOriginal => {
                                fd_io::save_tiff16(&print, &path, &meta)
                            }
                        }
                    }
                }
                .map_err(|e| e.to_string())?;
                if job.write_recipe {
                    record.image_adjustments = serde_json::to_value(job.adjust).ok();
                    record.camera = job.source.capture().map(|c| c.summary());
                    std::fs::write(recipe_path(&path), record.to_json())
                        .map_err(|e| e.to_string())?;
                }
                Ok(path)
            })();
            let msg = match result {
                Ok(tiff) => Msg::Exported {
                    tiff,
                    millis: start.elapsed().as_millis(),
                },
                Err(error) => Msg::ExportFailed { error },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        })
        .expect("spawn export thread");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn job(dir: &Path, format: Format, conflict: Conflict) -> ExportJob {
        let scene = SceneImage::Mono {
            y: fd_core::Plane::from_fn(96, 64, |x, y| 0.01 + (x + y) as f32 / 160.0).unwrap(),
        };
        ExportJob {
            source: Arc::new(Source::Raster(scene)),
            source_path: PathBuf::from("/photos/frame 01.tif"),
            style: fd_profiles::Style::Mono(fd_profiles::mono::builtin_styles().remove(0)),
            adjust: RawAdjust {
                rotation: 1,
                ..Default::default()
            },
            target: dir.join(format!("out.{}", format.extension())),
            format,
            jpeg_quality: 80,
            conflict,
            long_edge: None,
            write_recipe: true,
        }
    }

    fn run(job: ExportJob) -> PathBuf {
        let (tx, rx) = std::sync::mpsc::channel();
        spawn_export(job, tx, egui::Context::default());
        match rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap() {
            Msg::Exported { tiff, .. } => tiff,
            Msg::ExportFailed { error } => panic!("{error}"),
            _ => panic!("unexpected message"),
        }
    }

    #[test]
    fn detail_rect_is_centred_and_kept_inside() {
        // Centred where there is room.
        assert_eq!(
            detail_rect(6000, 4000, [0.5, 0.5], [512, 512]),
            (2744, 1744, 512, 512)
        );
        let (x, y, w, h) = detail_rect(6000, 4000, [0.3, 0.7], [1024, 1024]);
        assert_eq!((x + w / 2, y + h / 2), (1800, 2800));
        // Moved inwards at the edges, never outside the image.
        assert_eq!(
            detail_rect(6000, 4000, [0.0, 1.0], [512, 512]),
            (0, 3488, 512, 512)
        );
        assert_eq!(
            detail_rect(6000, 4000, [1.0, 0.0], [512, 512]),
            (5488, 0, 512, 512)
        );
        // Images smaller than the crop give the whole image.
        assert_eq!(
            detail_rect(300, 200, [0.9, 0.9], [512, 512]),
            (0, 0, 300, 200)
        );
        // Rectangular crops (the zoomed main view).
        assert_eq!(
            detail_rect(6000, 4000, [0.5, 0.5], [1600, 900]),
            (2200, 1550, 1600, 900)
        );
    }

    #[test]
    fn exports_carry_source_exif_in_every_format() {
        let dir = std::env::temp_dir().join(format!("fd-exif-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A source JPEG with camera EXIF and a non-default orientation.
        let source = dir.join("source.jpg");
        let make = exif::Field {
            tag: exif::Tag::Make,
            ifd_num: exif::In::PRIMARY,
            value: exif::Value::Ascii(vec![b"NIKON CORPORATION".to_vec()]),
        };
        let src_meta = fd_io::ExportMetadata {
            exif: Some(fd_io::Exif::from_fields(vec![make])),
            software: "Camera firmware".into(),
            comment: None,
        };
        let plane = fd_core::Plane::from_fn(96, 64, |x, y| 0.01 + (x + y) as f32 / 160.0).unwrap();
        fd_io::save_grey_jpeg(&plane, &source, 90, &src_meta).unwrap();
        let job_for = |format| {
            let mut j = job(&dir, format, Conflict::Overwrite);
            j.source_path = source.clone();
            j
        };
        for format in [Format::Tiff16, Format::Jpeg, Format::Png16] {
            let out = run(job_for(format));
            // Read everything the file holds (fd_io::read_exif filters for re-export).
            let mut reader = std::io::BufReader::new(std::fs::File::open(&out).unwrap());
            let exif = exif::Reader::new()
                .read_from_container(&mut reader)
                .unwrap_or_else(|e| panic!("{format:?}: no EXIF: {e}"));
            let text = |t| {
                exif.get_field(t, exif::In::PRIMARY)
                    .map(|f| f.display_value().to_string())
                    .unwrap_or_default()
            };
            assert!(
                text(exif::Tag::Make).contains("NIKON"),
                "{format:?}: camera kept"
            );
            assert!(
                text(exif::Tag::Software).contains("Film Darkroom"),
                "{format:?}"
            );
            // Rotated a quarter turn on export: dimensions follow the output.
            assert_eq!(text(exif::Tag::PixelXDimension), "64", "{format:?}");
            assert!(
                exif.get_field(exif::Tag::UserComment, exif::In::PRIMARY)
                    .is_some(),
                "{format:?}"
            );
            assert_eq!(
                text(exif::Tag::Orientation),
                "row 0 at top and column 0 at left"
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// With `FILM_RAW_SAMPLE` set to a raw file, export it and check the camera record
    /// survives. `FILM_KEEP_EXPORTS=1` leaves the files in the temp folder for inspection.
    #[test]
    fn raw_export_keeps_camera_exif_when_sample_available() {
        let Some(sample) = std::env::var_os("FILM_RAW_SAMPLE").map(PathBuf::from) else {
            eprintln!("skipped: set FILM_RAW_SAMPLE");
            return;
        };
        let Ok(source) = Source::open(&sample) else {
            eprintln!("skipped: sample can't be decoded");
            return;
        };
        let dir = std::env::temp_dir().join(format!("fd-raw-exif-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let source = Arc::new(source);
        for format in [Format::Jpeg, Format::Tiff16] {
            let mut j = job(&dir, format, Conflict::Overwrite);
            j.source = source.clone();
            j.source_path = sample.clone();
            j.adjust = RawAdjust::default();
            j.long_edge = Some(1200);
            let out = run(j);
            let mut reader = std::io::BufReader::new(std::fs::File::open(&out).unwrap());
            let exif = exif::Reader::new()
                .read_from_container(&mut reader)
                .unwrap();
            for tag in [
                exif::Tag::Make,
                exif::Tag::Model,
                exif::Tag::ExposureTime,
                exif::Tag::FNumber,
                exif::Tag::PhotographicSensitivity,
                exif::Tag::DateTimeOriginal,
                exif::Tag::FocalLength,
            ] {
                assert!(
                    exif.get_field(tag, exif::In::PRIMARY).is_some(),
                    "{format:?}: {tag} missing"
                );
            }
            assert!(
                exif.get_field(exif::Tag::MakerNote, exif::In::PRIMARY)
                    .is_none()
            );
            eprintln!("{}", out.display());
        }
        if std::env::var_os("FILM_KEEP_EXPORTS").is_none() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn colour_styles_export_in_colour() {
        let dir = std::env::temp_dir().join(format!("fd-colour-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for format in [Format::Tiff16, Format::Jpeg, Format::Png16] {
            let mut j = job(&dir, format, Conflict::Overwrite);
            j.style = fd_profiles::Style::Colour(fd_profiles::colour::builtin_styles().remove(0));
            let out = run(j);
            let img = image::open(&out).unwrap();
            assert!(
                matches!(
                    img,
                    image::DynamicImage::ImageRgb16(_) | image::DynamicImage::ImageRgb8(_)
                ),
                "{format:?}"
            );
            let json = std::fs::read_to_string(recipe_path(&out)).unwrap();
            assert!(json.contains("\"process\": \"colour\""), "{json}");
            assert!(!json.contains("resolved_time_min"));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn exports_each_format_with_recipe_and_conflict_policy() {
        let dir = std::env::temp_dir().join(format!("fd-export-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let tiff = run(job(&dir, Format::Tiff16, Conflict::AddSuffix));
        let img = image::open(&tiff).unwrap();
        assert_eq!(
            (img.width(), img.height()),
            (64, 96),
            "rotated a quarter turn"
        );
        assert!(matches!(img, image::DynamicImage::ImageLuma16(_)));
        let json = std::fs::read_to_string(recipe_path(&tiff)).unwrap();
        assert!(json.contains("\"film\": \"tri-x\"") && json.contains("\"rotation\": 1"));
        assert!(json.contains("\"process\": \"mono\""), "{json}");

        let jpg = run(job(&dir, Format::Jpeg, Conflict::AddSuffix));
        assert!(matches!(
            image::open(&jpg).unwrap(),
            image::DynamicImage::ImageLuma8(_)
        ));

        // A second export to the same name: suffix, or overwrite.
        assert_eq!(
            run(job(&dir, Format::Jpeg, Conflict::AddSuffix)),
            dir.join("out-2.jpg")
        );
        assert_eq!(
            run(job(&dir, Format::Jpeg, Conflict::Overwrite)),
            dir.join("out.jpg")
        );

        let mut small = job(&dir, Format::Png16, Conflict::Overwrite);
        small.long_edge = Some(48);
        small.write_recipe = false;
        let png = run(small);
        let img = image::open(&png).unwrap();
        assert_eq!(img.width().max(img.height()), 48);
        assert!(!recipe_path(&png).exists());
        assert!(recipe_path(&jpg).exists() && recipe_path(&tiff).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
