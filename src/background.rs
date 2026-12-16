//! Background images behind the pages (set by a theme, see `themes.rs`).
//!
//! An image is decoded, shrunk and blurred on a background thread, so a big
//! photo never freezes the window; the finished picture is uploaded to the GPU
//! as a texture. The image is laid out over the *whole window* (scaled to cover
//! it) and then only drawn in the page area, so it continues behind the
//! navigation bar, which stays plain and opaque on top.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::SystemTime;

use eframe::egui::{self, pos2, Color32, ColorImage, Painter, Rect, TextureHandle, TextureOptions};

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

/// Reads the image file, shrinks it and applies the blur.
pub fn load_image(background: &Background) -> Result<ColorImage, String> {
    let name = background
        .image
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let image = image::ImageReader::open(&background.image)
        .map_err(|e| format!("{name}: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("{name}: {e}"))?
        .decode()
        .map_err(|e| format!("{name}: {e}"))?;

    let (width, height) = (image.width() as f32, image.height() as f32);
    let scale = if background.blur > 0.0 {
        (BLUR_REFERENCE_WIDTH / width).min(1.0) / (1.0 + background.blur / BLUR_SHRINK)
    } else {
        (MAX_SIDE / width.max(height)).min(1.0)
    };
    let mut image = if scale < 1.0 {
        let new_width = ((width * scale).round() as u32).max(8);
        let new_height = ((height * scale).round() as u32).max(8);
        image.resize_exact(new_width, new_height, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    if background.blur > 0.0 {
        let sigma = background.blur * image.width() as f32 / BLUR_REFERENCE_WIDTH;
        image = image.blur(sigma.max(0.5));
    }

    let rgb = image.to_rgb8();
    Ok(ColorImage::from_rgb(
        [rgb.width() as usize, rgb.height() as usize],
        rgb.as_raw(),
    ))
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

/// Draws the background into `area` (the page): the image covers the whole
/// `window`, only the part inside `area` is visible, then it is dimmed.
pub fn paint(painter: &Painter, area: Rect, window: Rect, texture: &TextureHandle, dim: f32) {
    let painter = painter.with_clip_rect(area);
    painter.image(
        texture.id(),
        cover_rect(window, texture.resolution_vec2()),
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    if dim > 0.0 {
        let alpha = (dim.clamp(0.0, 1.0) * 255.0).round() as u8;
        painter.rect_filled(area, 0.0, Color32::from_black_alpha(alpha));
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

type Loaded = (Key, Result<ColorImage, String>);

/// Loads background images in the background and keeps the finished textures.
pub struct BackgroundCache {
    states: HashMap<Key, State>,
    sender: Sender<Loaded>,
    receiver: Receiver<Loaded>,
}

impl Default for BackgroundCache {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            states: HashMap::new(),
            sender,
            receiver,
        }
    }
}

impl BackgroundCache {
    /// The texture for `background`, or `None` while it is still loading (or
    /// failed). The first call starts loading it.
    pub fn get(&mut self, ctx: &egui::Context, background: &Background) -> Option<TextureHandle> {
        self.collect_finished(ctx);

        let key = Key::of(background);
        match self.states.get(&key) {
            Some(State::Ready(texture)) => return Some(texture.clone()),
            Some(State::Loading | State::Failed(_)) => return None,
            None => {}
        }

        if self.states.len() >= MAX_CACHED {
            // Drop pictures nobody asked for lately; keep the ones in progress.
            self.states
                .retain(|_, state| matches!(state, State::Loading));
        }
        self.states.insert(key.clone(), State::Loading);

        let background = background.clone();
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = load_image(&background);
            // The app may be gone already; nothing to do then.
            let _ = sender.send((key, result));
            ctx.request_repaint();
        });
        None
    }

    /// Turns pictures that finished loading into textures.
    fn collect_finished(&mut self, ctx: &egui::Context) {
        while let Ok((key, result)) = self.receiver.try_recv() {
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
        assert!(cache.get(&ctx, &good).is_none());
        assert!(cache.get(&ctx, &bad).is_none());

        let started = Instant::now();
        let texture = loop {
            if let Some(texture) = cache.get(&ctx, &good) {
                break texture;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "took too long");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(texture.resolution(), [64, 40]);

        while cache.is_loading() {
            assert!(started.elapsed() < Duration::from_secs(10), "took too long");
            std::thread::sleep(Duration::from_millis(10));
            cache.get(&ctx, &good);
        }
        assert!(cache.get(&ctx, &bad).is_none());
        let errors = cache.errors();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].starts_with("missing.png: "), "{errors:?}");

        // Another blur is another picture; the same request is reused.
        let before = cache.states.len();
        cache.get(&ctx, &good);
        assert_eq!(cache.states.len(), before);
        cache.get(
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
        cache.get(&ctx, &old);
        cache.get(&ctx, &new);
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
}
