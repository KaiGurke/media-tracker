//! Background images behind the pages (set by a theme, see `themes.rs`).
//!
//! An image is decoded, shrunk and blurred on a background thread, so a big
//! photo never freezes the window; the finished picture is uploaded to the GPU
//! as a texture. The image is laid out over the *whole window* (scaled to cover
//! it) and then only drawn in the page area, so it continues behind the
//! navigation bar, which stays plain and opaque on top.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::SystemTime;

use eframe::egui::{self, pos2, Color32, ColorImage, Painter, Rect, TextureHandle, TextureOptions};
use image::DynamicImage;

use crate::themes::Background;

/// Blur is measured against an image this wide: `blur: 10` blurs by about 10
/// pixels of a 1920 pixel wide picture, whatever the real size of the file is.
const BLUR_REFERENCE_WIDTH: f32 = 1920.0;
/// Sharp images are shrunk to at most this many pixels on the long side.
const MAX_SIDE: f32 = 2560.0;
/// Blurring works on a smaller copy (the blur hides the missing detail and the
/// GPU smooths it when scaling up). The copy is `1 + blur / BLUR_SHRINK` times
/// smaller, which keeps the blur kernel small and fast.
const BLUR_SHRINK: f32 = 4.0;
/// Loaded images that are kept before old ones are dropped.
const MAX_CACHED: usize = 16;

/// Reads and decodes the picture file.
fn decode(path: &Path) -> Result<DynamicImage, String> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    image::ImageReader::open(path)
        .map_err(|e| format!("{name}: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("{name}: {e}"))?
        .decode()
        .map_err(|e| format!("{name}: {e}"))
}

/// Shrinks a decoded picture and applies the blur.
fn process(image: &DynamicImage, blur: f32) -> ColorImage {
    let (width, height) = (image.width() as f32, image.height() as f32);
    let scale = if blur > 0.0 {
        (BLUR_REFERENCE_WIDTH / width).min(1.0) / (1.0 + blur / BLUR_SHRINK)
    } else {
        (MAX_SIDE / width.max(height)).min(1.0)
    };
    let rgb = if scale < 1.0 {
        let new_width = ((width * scale).round() as u32).max(8);
        let new_height = ((height * scale).round() as u32).max(8);
        let mut small =
            image.resize_exact(new_width, new_height, image::imageops::FilterType::Triangle);
        if blur > 0.0 {
            let sigma = blur * small.width() as f32 / BLUR_REFERENCE_WIDTH;
            small = small.blur(sigma.max(0.5));
        }
        small.to_rgb8()
    } else if blur > 0.0 {
        // A small picture: blur it as it is.
        let sigma = blur * image.width() as f32 / BLUR_REFERENCE_WIDTH;
        image.blur(sigma.max(0.5)).to_rgb8()
    } else {
        image.to_rgb8()
    };
    ColorImage::from_rgb([rgb.width() as usize, rgb.height() as usize], rgb.as_raw())
}

/// Reads the image file, shrinks it and applies the blur.
#[cfg(test)]
fn load_image(background: &Background) -> Result<ColorImage, String> {
    decode(&background.image).map(|image| process(&image, background.blur))
}

/// Where to draw an image of `image_size` so that it covers `window` completely
/// (scaled up evenly, centered, the overflow cut off).
pub fn cover_rect(window: Rect, image_size: egui::Vec2) -> Rect {
    if image_size.x <= 0.0 || image_size.y <= 0.0 {
        return window;
    }
    let scale = (window.width() / image_size.x).max(window.height() / image_size.y);
    Rect::from_center_size(window.center(), image_size * scale)
}

/// One picture on screen: the texture and how much to dim it.
#[derive(Clone)]
pub struct Layer {
    pub texture: TextureHandle,
    pub dim: f32,
}

impl Layer {
    fn same_as(&self, other: &Layer) -> bool {
        self.texture.id() == other.texture.id() && self.dim == other.dim
    }
}

/// Draws a background layer into `area` (the page): the picture covers the whole
/// `window`, only the part inside `area` is visible, then it is dimmed. `alpha`
/// (0 to 1) fades the whole layer, dim included.
pub fn paint(painter: &Painter, area: Rect, window: Rect, layer: &Layer, alpha: f32) {
    let alpha = alpha.clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return;
    }
    let painter = painter.with_clip_rect(area);
    painter.image(
        layer.texture.id(),
        cover_rect(window, layer.texture.resolution_vec2()),
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        // A white tint with this alpha scales the picture's (premultiplied)
        // color and opacity.
        Color32::from_white_alpha((alpha * 255.0).round() as u8),
    );
    let dim = layer.dim.clamp(0.0, 1.0) * alpha;
    if dim > 0.0 {
        painter.rect_filled(
            area,
            0.0,
            Color32::from_black_alpha((dim * 255.0).round() as u8),
        );
    }
}

/// How long a picture takes to fade in or out, in seconds.
pub const FADE_SECONDS: f64 = 0.35;

/// What the page should show right now.
pub enum Wanted {
    /// This picture.
    Image(Layer),
    /// A picture that is still loading: keep showing what is there.
    Loading,
    /// No picture.
    Nothing,
}

/// Fades between background pictures: a new picture fades in over the old one,
/// and a page without picture fades the old one out, instead of switching
/// abruptly.
pub struct Fader {
    current: Option<Layer>,
    previous: Option<Layer>,
    started: f64,
}

impl Default for Fader {
    fn default() -> Self {
        Self {
            current: None,
            previous: None,
            // Long ago, so that the first picture is simply there.
            started: f64::NEG_INFINITY,
        }
    }
}

fn smoothstep(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)) as f32
}

impl Fader {
    /// How far the fade has come, 0 to 1 (eased).
    fn progress(&self, now: f64) -> f32 {
        smoothstep((now - self.started) / FADE_SECONDS)
    }

    /// Tells the fader what the page wants to show at time `now` (seconds).
    pub fn update(&mut self, now: f64, wanted: Wanted) {
        if self.previous.is_some() && self.progress(now) >= 1.0 {
            self.previous = None;
        }
        match wanted {
            Wanted::Loading => {}
            Wanted::Image(layer) => {
                if self.current.as_ref().is_some_and(|c| c.same_as(&layer)) {
                    return;
                }
                self.previous = self.current.replace(layer);
                self.started = now;
            }
            Wanted::Nothing => {
                if self.current.is_some() {
                    self.previous = self.current.take();
                    self.started = now;
                }
            }
        }
    }

    /// Whether something is fading (so the window has to keep redrawing).
    pub fn is_fading(&self, now: f64) -> bool {
        self.progress(now) < 1.0 && (self.previous.is_some() || self.current.is_some())
    }

    /// The layers to draw at time `now`, bottom first, with their opacity.
    pub fn layers(&self, now: f64) -> Vec<(&Layer, f32)> {
        let progress = self.progress(now);
        let mut layers = Vec::new();
        if let Some(previous) = &self.previous {
            // Under a new picture the old one stays fully visible, which makes
            // a true crossfade; with nothing to replace it, it fades away.
            let alpha = if self.current.is_some() {
                1.0
            } else {
                1.0 - progress
            };
            layers.push((previous, alpha));
        }
        if let Some(current) = &self.current {
            layers.push((current, progress));
        }
        layers
    }
}

/// What identifies a loaded picture: the file (and when it last changed) and
/// the blur it was made with. The dim is applied when drawing, not baked in.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    path: PathBuf,
    stamp: Option<SystemTime>,
    blur_bits: u32,
}

impl Key {
    fn of(background: &Background) -> Self {
        Self {
            path: background.image.clone(),
            stamp: background.stamp,
            blur_bits: background.blur.to_bits(),
        }
    }
}

enum State {
    Loading,
    Ready(TextureHandle),
    Failed(String),
}

/// Where a picture stands.
pub enum Lookup {
    Ready(TextureHandle),
    Loading,
    Failed,
}

/// One picture file to decode once and turn into one or more blur variants.
struct Job {
    path: PathBuf,
    variants: Vec<(Key, f32)>,
}

type Loaded = (Key, Result<ColorImage, String>);

/// Loads background images on one worker thread and keeps the finished
/// textures. The worker takes the jobs in order, so what the page shows now is
/// loaded before what is only fetched ahead of time.
pub struct BackgroundCache {
    states: HashMap<Key, State>,
    jobs: Option<Sender<Job>>,
    results_in: Sender<Loaded>,
    results: Receiver<Loaded>,
}

impl Default for BackgroundCache {
    fn default() -> Self {
        let (results_in, results) = channel();
        Self {
            states: HashMap::new(),
            jobs: None,
            results_in,
            results,
        }
    }
}

impl BackgroundCache {
    /// Where `background` stands. The first call starts loading it.
    pub fn lookup(&mut self, ctx: &egui::Context, background: &Background) -> Lookup {
        self.collect_finished(ctx);

        let key = Key::of(background);
        match self.states.get(&key) {
            Some(State::Ready(texture)) => return Lookup::Ready(texture.clone()),
            Some(State::Loading) => return Lookup::Loading,
            Some(State::Failed(_)) => return Lookup::Failed,
            None => {}
        }
        self.start(ctx, std::slice::from_ref(background));
        Lookup::Loading
    }

    /// Starts loading pictures that will probably be needed soon (the other
    /// pages of the theme), so they are there when the user gets to them. Does
    /// nothing for pictures that are already loaded or on their way.
    pub fn prefetch(&mut self, ctx: &egui::Context, backgrounds: &[Background]) {
        self.start(ctx, backgrounds);
    }

    /// Queues `backgrounds` that are not known yet. Variants of the same file
    /// share one job, so the file is only decoded once.
    /// Returns how many files were queued.
    fn start(&mut self, ctx: &egui::Context, backgrounds: &[Background]) -> usize {
        let mut jobs: Vec<Job> = Vec::new();
        for background in backgrounds {
            let key = Key::of(background);
            if self.states.contains_key(&key) {
                continue;
            }
            if self.states.len() >= MAX_CACHED {
                // Drop pictures nobody asked for lately; keep the ones in progress.
                self.states
                    .retain(|_, state| matches!(state, State::Loading));
            }
            self.states.insert(key.clone(), State::Loading);
            let variant = (key, background.blur);
            match jobs.iter_mut().find(|job| {
                job.path == background.image && job.variants[0].0.stamp == variant.0.stamp
            }) {
                Some(job) => job.variants.push(variant),
                None => jobs.push(Job {
                    path: background.image.clone(),
                    variants: vec![variant],
                }),
            }
        }
        let queued = jobs.len();
        for job in jobs {
            let sender = self.worker(ctx);
            // The worker only stops when the cache is gone.
            let _ = sender.send(job);
        }
        queued
    }

    /// The channel to the worker thread, which is started on first use.
    fn worker(&mut self, ctx: &egui::Context) -> &Sender<Job> {
        self.jobs.get_or_insert_with(|| {
            let (jobs, queue) = channel::<Job>();
            let results = self.results_in.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                // Ends when the cache (the sending side) is dropped.
                while let Ok(job) = queue.recv() {
                    match decode(&job.path) {
                        Ok(image) => {
                            for (key, blur) in job.variants {
                                let _ = results.send((key, Ok(process(&image, blur))));
                                ctx.request_repaint();
                            }
                        }
                        Err(reason) => {
                            for (key, _) in job.variants {
                                let _ = results.send((key, Err(reason.clone())));
                            }
                            ctx.request_repaint();
                        }
                    }
                }
            });
            jobs
        })
    }

    /// Turns pictures that finished loading into textures.
    fn collect_finished(&mut self, ctx: &egui::Context) {
        while let Ok((key, result)) = self.results.try_recv() {
            let state = match result {
                Ok(image) => {
                    let name = key.path.display().to_string();
                    State::Ready(ctx.load_texture(name, image, TextureOptions::LINEAR))
                }
                Err(reason) => State::Failed(reason),
            };
            self.states.insert(key, state);
        }
    }

    /// Why pictures could not be loaded, one message each.
    pub fn errors(&self) -> Vec<String> {
        let mut errors: Vec<String> = self
            .states
            .values()
            .filter_map(|state| match state {
                State::Failed(reason) => Some(reason.clone()),
                _ => None,
            })
            .collect();
        errors.sort();
        errors
    }

    /// Forgets failures, so those pictures are tried again when needed.
    pub fn forget_failures(&mut self) {
        self.states
            .retain(|_, state| !matches!(state, State::Failed(_)));
    }

    /// Whether any picture is still being loaded.
    #[cfg(test)]
    fn is_loading(&self) -> bool {
        self.states
            .values()
            .any(|state| matches!(state, State::Loading))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{Duration, Instant};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "media-tracker-background-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A 64x40 picture: left half white, right half black, saved as `file`.
    fn write_test_image(dir: &std::path::Path, file: &str) -> PathBuf {
        let image = image::RgbImage::from_fn(64, 40, |x, _| {
            if x < 32 {
                image::Rgb([255, 255, 255])
            } else {
                image::Rgb([0, 0, 0])
            }
        });
        let path = dir.join(file);
        image.save(&path).unwrap();
        path
    }

    fn background(image: PathBuf, blur: f32) -> Background {
        Background {
            image,
            blur,
            dim: 0.0,
            stamp: None,
        }
    }

    /// The texture of `background` if it has finished loading.
    fn get(
        cache: &mut BackgroundCache,
        ctx: &egui::Context,
        background: &Background,
    ) -> Option<TextureHandle> {
        match cache.lookup(ctx, background) {
            Lookup::Ready(texture) => Some(texture),
            _ => None,
        }
    }

    fn brightness(image: &ColorImage, x: usize, y: usize) -> u8 {
        image.pixels()[y * image.resolution()[0] + x].r()
    }

    #[test]
    fn a_sharp_image_keeps_its_pixels() {
        let dir = temp_dir("sharp");
        let path = write_test_image(&dir, "half.png");
        let image = load_image(&background(path, 0.0)).unwrap();
        assert_eq!(image.resolution(), [64, 40]);
        assert_eq!(brightness(&image, 10, 5), 255);
        assert_eq!(brightness(&image, 31, 5), 255);
        assert_eq!(brightness(&image, 32, 5), 0, "the edge is still hard");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn blur_softens_the_edge_and_shrinks_the_picture() {
        let dir = temp_dir("blur");
        let path = write_test_image(&dir, "half.png");
        let blurred = load_image(&background(path, 20.0)).unwrap();
        assert!(blurred.resolution()[0] < 64, "the blurred copy is smaller");

        let width = blurred.resolution()[0];
        let middle = width / 2;
        let at_edge = brightness(&blurred, middle, 2);
        assert!(
            at_edge > 20 && at_edge < 235,
            "pixels at the edge are gray after blurring, got {at_edge}"
        );
        // Far from the edge it is still (nearly) white and black.
        assert!(brightness(&blurred, 0, 2) > 200);
        assert!(brightness(&blurred, width - 1, 2) < 55);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn big_images_are_shrunk_but_keep_their_shape() {
        let dir = temp_dir("big");
        let image = image::RgbImage::from_pixel(3200, 1600, image::Rgb([10, 20, 30]));
        let path = dir.join("big.png");
        image.save(&path).unwrap();

        let sharp = load_image(&background(path.clone(), 0.0)).unwrap();
        assert_eq!(sharp.resolution(), [2560, 1280]);
        let blurred = load_image(&background(path, 50.0)).unwrap();
        assert_eq!(
            blurred.resolution()[0] / blurred.resolution()[1],
            2,
            "the aspect ratio is kept: {:?}",
            blurred.resolution()
        );
        assert!(
            blurred.resolution()[0] < 400,
            "a strong blur works on a small copy"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unreadable_images_give_a_message_with_the_file_name() {
        let dir = temp_dir("bad");
        let missing = load_image(&background(dir.join("nothing.jpg"), 0.0)).unwrap_err();
        assert!(missing.starts_with("nothing.jpg: "), "{missing}");

        let fake = dir.join("fake.png");
        fs::write(&fake, "this is not a picture").unwrap();
        let broken = load_image(&background(fake, 0.0)).unwrap_err();
        assert!(broken.starts_with("fake.png: "), "{broken}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_image_covers_the_whole_window() {
        let window = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(900.0, 600.0));

        // Wider than the window: scaled to the height, sides cut off.
        let wide = cover_rect(window, egui::vec2(1920.0, 1080.0));
        assert_eq!(wide.height(), 600.0);
        assert!(wide.width() > 900.0);
        assert_eq!(wide.center(), window.center());

        // Taller than the window: scaled to the width, top and bottom cut off.
        let tall = cover_rect(window, egui::vec2(500.0, 1000.0));
        assert_eq!(tall.width(), 900.0);
        assert!(tall.height() > 600.0);

        // Whatever the shape, the window is inside the drawn image.
        for size in [egui::vec2(10.0, 10.0), egui::vec2(4000.0, 100.0)] {
            let drawn = cover_rect(window, size);
            assert!(drawn.contains_rect(window.shrink(0.01)), "{size:?}");
            let ratio = drawn.width() / drawn.height();
            assert!((ratio - size.x / size.y).abs() < 1e-3, "shape is kept");
        }
    }

    #[test]
    fn the_cache_loads_in_the_background_and_reports_failures() {
        let dir = temp_dir("cache");
        let ctx = egui::Context::default();
        let mut cache = BackgroundCache::default();
        let good = background(write_test_image(&dir, "half.png"), 0.0);
        let bad = background(dir.join("missing.png"), 0.0);

        // The first request only starts the work.
        assert!(get(&mut cache, &ctx, &good).is_none());
        assert!(get(&mut cache, &ctx, &bad).is_none());

        let started = Instant::now();
        let texture = loop {
            if let Some(texture) = get(&mut cache, &ctx, &good) {
                break texture;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "took too long");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(texture.resolution(), [64, 40]);

        while cache.is_loading() {
            assert!(started.elapsed() < Duration::from_secs(10), "took too long");
            std::thread::sleep(Duration::from_millis(10));
            get(&mut cache, &ctx, &good);
        }
        assert!(get(&mut cache, &ctx, &bad).is_none());
        let errors = cache.errors();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].starts_with("missing.png: "), "{errors:?}");

        // Another blur is another picture; the same request is reused.
        let before = cache.states.len();
        get(&mut cache, &ctx, &good);
        assert_eq!(cache.states.len(), before);
        get(
            &mut cache,
            &ctx,
            &Background {
                blur: 5.0,
                ..good.clone()
            },
        );
        assert_eq!(cache.states.len(), before + 1);

        cache.forget_failures();
        assert!(cache.errors().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_edited_image_file_is_loaded_again() {
        let dir = temp_dir("stamp");
        let ctx = egui::Context::default();
        let mut cache = BackgroundCache::default();
        let path = write_test_image(&dir, "half.png");
        let old = Background {
            stamp: Some(SystemTime::UNIX_EPOCH),
            ..background(path, 0.0)
        };
        let new = Background {
            stamp: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(60)),
            ..old.clone()
        };
        get(&mut cache, &ctx, &old);
        get(&mut cache, &ctx, &new);
        assert_eq!(
            cache.states.len(),
            2,
            "a new modification time is a new picture"
        );
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn the_xp_example_picture_loads_sharp_and_blurred() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/themes");
        let image = dir.join("xp-bliss.jpg");
        let started = Instant::now();
        let sharp = load_image(&background(image.clone(), 0.0)).unwrap();
        assert_eq!(sharp.resolution(), [1920, 1200]);
        for blur in [3.0, 12.0, 50.0] {
            let blurred = load_image(&background(image.clone(), blur)).unwrap();
            let [width, height] = blurred.resolution();
            assert!(width < 1920 && width >= 8, "{width}");
            let expected = width as f32 * 1200.0 / 1920.0;
            assert!(
                (height as f32 - expected).abs() <= 1.0,
                "shape kept at blur {blur}: {width}x{height}"
            );
        }
        // Even unoptimized (a debug build) this is quick, and it runs off the
        // UI thread anyway.
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "{:?}",
            started.elapsed()
        );
    }
    /// Prints how long the example pictures take to load. Run with
    /// `cargo test timing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn timing() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/themes");
        for file in ["xp-bliss.jpg", "frutiger-aero-bg.jpg"] {
            for blur in [0.0, 3.0, 14.0] {
                let started = Instant::now();
                load_image(&background(dir.join(file), blur)).unwrap();
                println!("{file} blur {blur}: {:?}", started.elapsed());
            }
        }
    }
    fn layer(ctx: &egui::Context, name: &str, dim: f32) -> Layer {
        Layer {
            texture: ctx.load_texture(
                name,
                ColorImage::filled([2, 2], Color32::WHITE),
                TextureOptions::LINEAR,
            ),
            dim,
        }
    }

    fn alphas(fader: &Fader, now: f64) -> Vec<f32> {
        fader
            .layers(now)
            .into_iter()
            .map(|(_, alpha)| alpha)
            .collect()
    }

    #[test]
    fn the_first_picture_fades_in_from_the_page_color() {
        let ctx = egui::Context::default();
        let mut fader = Fader::default();
        assert!(alphas(&fader, 0.0).is_empty());
        assert!(!fader.is_fading(0.0));

        fader.update(10.0, Wanted::Image(layer(&ctx, "a", 0.0)));
        assert_eq!(alphas(&fader, 10.0), [0.0]);
        let middle = alphas(&fader, 10.0 + FADE_SECONDS / 2.0)[0];
        assert!(middle > 0.3 && middle < 0.7, "{middle}");
        assert!(fader.is_fading(10.1));
        // Done: fully there and no more redrawing needed.
        assert_eq!(alphas(&fader, 10.0 + FADE_SECONDS), [1.0]);
        assert!(!fader.is_fading(10.0 + FADE_SECONDS));
    }

    #[test]
    fn a_new_picture_crossfades_over_the_old_one() {
        let ctx = egui::Context::default();
        let mut fader = Fader::default();
        fader.update(0.0, Wanted::Image(layer(&ctx, "a", 0.0)));
        fader.update(5.0, Wanted::Image(layer(&ctx, "b", 0.0)));

        // The old picture stays at full strength underneath while the new one
        // comes in on top: no dip to the page color in the middle.
        for step in 0..=10 {
            let now = 5.0 + FADE_SECONDS * step as f64 / 10.0;
            let layers = alphas(&fader, now);
            assert_eq!(layers.len(), 2, "both pictures during the fade");
            assert_eq!(layers[0], 1.0);
        }
        let mut last = 0.0;
        for step in 0..=10 {
            let alpha = alphas(&fader, 5.0 + FADE_SECONDS * step as f64 / 10.0)[1];
            assert!(alpha >= last);
            last = alpha;
        }
        // After the fade the old picture is dropped.
        fader.update(6.0, Wanted::Loading);
        assert_eq!(alphas(&fader, 6.0), [1.0]);
    }

    #[test]
    fn a_picture_that_is_still_loading_keeps_the_old_one_on_screen() {
        let ctx = egui::Context::default();
        let mut fader = Fader::default();
        fader.update(0.0, Wanted::Image(layer(&ctx, "a", 0.0)));
        fader.update(5.0, Wanted::Loading);
        fader.update(6.0, Wanted::Loading);
        assert_eq!(alphas(&fader, 6.0), [1.0], "no flash of the page color");
    }

    #[test]
    fn a_page_without_a_picture_fades_the_old_one_out() {
        let ctx = egui::Context::default();
        let mut fader = Fader::default();
        fader.update(0.0, Wanted::Image(layer(&ctx, "a", 0.0)));
        fader.update(5.0, Wanted::Nothing);
        assert_eq!(alphas(&fader, 5.0), [1.0]);
        let middle = alphas(&fader, 5.0 + FADE_SECONDS / 2.0)[0];
        assert!(middle > 0.3 && middle < 0.7, "{middle}");
        assert!(fader.is_fading(5.1));
        fader.update(5.0 + FADE_SECONDS, Wanted::Nothing);
        assert!(alphas(&fader, 6.0).is_empty());
        // Nothing to fade at all: nothing happens.
        fader.update(7.0, Wanted::Nothing);
        assert!(!fader.is_fading(7.0));
    }

    #[test]
    fn asking_for_the_same_picture_again_does_not_restart_the_fade() {
        let ctx = egui::Context::default();
        let mut fader = Fader::default();
        let a = layer(&ctx, "a", 0.3);
        fader.update(0.0, Wanted::Image(a.clone()));
        fader.update(0.1, Wanted::Image(a.clone()));
        assert_eq!(alphas(&fader, FADE_SECONDS), [1.0]);
        // The same picture with another dim is another look: it crossfades.
        fader.update(2.0, Wanted::Image(Layer { dim: 0.6, ..a }));
        assert_eq!(alphas(&fader, 2.0).len(), 2);
    }

    #[test]
    fn prefetching_decodes_each_file_once_for_all_its_blurs() {
        let dir = temp_dir("prefetch");
        let ctx = egui::Context::default();
        let mut cache = BackgroundCache::default();
        let a = write_test_image(&dir, "a.png");
        let b = write_test_image(&dir, "b.png");
        let wanted = [
            background(a.clone(), 0.0),
            background(a.clone(), 5.0),
            background(a.clone(), 20.0),
            background(b.clone(), 0.0),
        ];

        // Four pictures, but only two files to decode.
        assert_eq!(cache.start(&ctx, &wanted), 2);
        // Asking again, or asking for one of them, queues nothing.
        assert_eq!(cache.start(&ctx, &wanted), 0);
        assert!(matches!(
            cache.lookup(&ctx, &wanted[1]),
            Lookup::Loading | Lookup::Ready(_)
        ));

        let started = Instant::now();
        while cache.is_loading() {
            assert!(started.elapsed() < Duration::from_secs(10), "took too long");
            std::thread::sleep(Duration::from_millis(10));
            cache.collect_finished(&ctx);
        }
        for background in &wanted {
            assert!(
                matches!(cache.lookup(&ctx, background), Lookup::Ready(_)),
                "{:?} blur {}",
                background.image,
                background.blur
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
