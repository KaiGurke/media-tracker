//! Glossy button overlays.
//!
//! A theme can make buttons glossy (`"glossy": true`, see `THEMES.md`). The
//! gloss is a layer of translucent white (and a little black) drawn over a
//! button's accent gradient, so it works with any accent color. Three looks,
//! each built from different shapes:
//!
//! * **Aqua**: a bright, rounded highlight over the upper half plus a soft glow
//!   at the bottom edge, like a drop of water.
//! * **Glass**: the button is split at its middle into a lighter top half and a
//!   darker bottom half with a sharp edge between them.
//! * **Streak**: slanted bands of light sweeping across, like a reflection.
//!
//! Everything stays inside the button's rounded outline.

use eframe::egui::epaint::Mesh;
use eframe::egui::{self, pos2, Color32, Painter, Pos2, Rect, Shape};

use super::nav::{rounded_outline, CORNER_SEGMENTS};
use crate::models::GlossStyle;

/// Translucent white. `alpha` is 0 to 1.
fn white(alpha: f32) -> Color32 {
    Color32::from_white_alpha((alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Translucent black. `alpha` is 0 to 1.
fn black(alpha: f32) -> Color32 {
    Color32::from_black_alpha((alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Blend two (premultiplied) colors, alpha included.
fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
        channel(a.a(), b.a()),
    )
}

/// A fan of triangles over the convex `points`, colored by `color_at`. The
/// color has to change linearly with the position (a vertical or horizontal
/// gradient), which a fan reproduces exactly.
fn fan(points: &[Pos2], color_at: impl Fn(Pos2) -> Color32) -> Shape {
    let mut mesh = Mesh::default();
    if points.len() < 3 {
        return Shape::mesh(mesh);
    }
    let center = points.iter().fold(Pos2::ZERO, |sum, p| sum + p.to_vec2()) / points.len() as f32;
    mesh.colored_vertex(center, color_at(center));
    for point in points {
        mesh.colored_vertex(*point, color_at(*point));
    }
    let count = points.len() as u32;
    for i in 0..count {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % count);
    }
    Shape::mesh(mesh)
}

/// A rounded rectangle whose color fades from `top` to `bottom`.
fn rounded_fade(rect: Rect, radius: f32, top: Color32, bottom: Color32) -> Shape {
    let outline = rounded_outline(rect, radius, CORNER_SEGMENTS);
    fan(&outline, |p| {
        blend(
            top,
            bottom,
            ((p.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0),
        )
    })
}

/// Cuts the polygon `subject` down to the part inside the convex polygon `clip`
/// (Sutherland-Hodgman).
fn clip_to_convex(subject: Vec<Pos2>, clip: &[Pos2]) -> Vec<Pos2> {
    // Which side is "inside" depends on the direction the outline runs in.
    let area: f32 = clip
        .iter()
        .zip(clip.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum();
    let side = if area >= 0.0 { 1.0 } else { -1.0 };
    let inside = |a: Pos2, b: Pos2, p: Pos2| {
        side * ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)) >= -1e-3
    };

    let mut output = subject;
    for (a, b) in clip.iter().zip(clip.iter().cycle().skip(1)) {
        let input = std::mem::take(&mut output);
        for (p, q) in input.iter().zip(input.iter().cycle().skip(1)) {
            let (p_in, q_in) = (inside(*a, *b, *p), inside(*a, *b, *q));
            if p_in != q_in {
                // The segment p-q crosses the clip edge a-b.
                let (d1, d2) = (*q - *p, *b - *a);
                let denominator = d1.x * d2.y - d1.y * d2.x;
                if denominator.abs() > f32::EPSILON {
                    let t = ((a.x - p.x) * d2.y - (a.y - p.y) * d2.x) / denominator;
                    output.push(*p + d1 * t);
                }
            }
            if q_in {
                output.push(*q);
            }
        }
        if output.is_empty() {
            break;
        }
    }
    output
}

/// The shapes of a glossy highlight over a button covering `rect` with corners
/// of `radius`. `intensity` (0 to 1) scales how strong the highlight is.
pub fn shapes(rect: Rect, radius: f32, style: GlossStyle, intensity: f32) -> Vec<Shape> {
    let i = intensity.clamp(0.0, 1.0);
    match style {
        GlossStyle::Aqua => aqua(rect, radius, i),
        GlossStyle::Glass => glass(rect, radius, i),
        GlossStyle::Streak => streak(rect, radius, i),
    }
}

/// Draws the gloss over a button. See [`shapes`].
pub fn paint(painter: &Painter, rect: Rect, radius: f32, style: GlossStyle, intensity: f32) {
    for shape in shapes(rect, radius, style, intensity) {
        painter.add(shape);
    }
}

fn aqua(rect: Rect, radius: f32, i: f32) -> Vec<Shape> {
    let side = 3.0;
    // Bright capsule over the upper half, strongest at the top.
    let highlight = Rect::from_min_max(
        pos2(rect.left() + side, rect.top() + 2.0),
        pos2(rect.right() - side, rect.top() + rect.height() * 0.5),
    );
    // Soft glow along the bottom edge: invisible at its top, brightest at the
    // bottom.
    let glow = Rect::from_min_max(
        pos2(rect.left() + 1.0, rect.top() + rect.height() * 0.5),
        pos2(rect.right() - 1.0, rect.bottom() - 1.0),
    );
    vec![
        rounded_fade(glow, radius - 1.0, white(0.0), white(0.34 * i)),
        rounded_fade(
            highlight,
            (radius - 1.0).max(3.0),
            white(0.78 * i),
            white(0.10 * i),
        ),
    ]
}

fn glass(rect: Rect, radius: f32, i: f32) -> Vec<Shape> {
    let outline = rounded_outline(rect, radius, CORNER_SEGMENTS);
    let corner = CORNER_SEGMENTS + 1; // points per rounded corner
    let middle = rect.center().y;
    let (left, right) = (rect.left(), rect.right());

    // The outline runs top-left, top-right, bottom-right, bottom-left corner.
    let mut top_half = outline[..2 * corner].to_vec();
    top_half.extend([pos2(right, middle), pos2(left, middle)]);
    let mut bottom_half = outline[2 * corner..].to_vec();
    bottom_half.extend([pos2(left, middle), pos2(right, middle)]);

    let half_height = (rect.height() / 2.0).max(1.0);
    vec![
        // Lighter top half, fading a little towards the edge in the middle.
        fan(&top_half, |p| {
            blend(
                white(0.36 * i),
                white(0.20 * i),
                ((p.y - rect.top()) / half_height).clamp(0.0, 1.0),
            )
        }),
        // Darker bottom half, darkest right below the edge.
        fan(&bottom_half, |p| {
            blend(
                black(0.20 * i),
                black(0.03 * i),
                ((p.y - middle) / half_height).clamp(0.0, 1.0),
            )
        }),
        // A thin bright line where the halves meet.
        Shape::line_segment(
            [pos2(left + 1.0, middle), pos2(right - 1.0, middle)],
            egui::Stroke::new(1.0, white(0.30 * i)),
        ),
    ]
}

fn streak(rect: Rect, radius: f32, i: f32) -> Vec<Shape> {
    let outline = rounded_outline(rect, radius, CORNER_SEGMENTS);
    let (top, bottom) = (rect.top() - 2.0, rect.bottom() + 2.0);
    // How far a band leans: it is `slant` further right at the top than at the
    // bottom.
    let slant = rect.height() * 0.6;
    let width = rect.width();

    // (start, end, opacity), as a fraction of the button's width.
    let bands = [(0.06, 0.34, 0.20), (0.40, 0.47, 0.38), (0.66, 0.72, 0.14)];
    bands
        .into_iter()
        .map(|(from, to, opacity)| {
            let x = |fraction: f32, y: f32| {
                rect.left() + width * fraction + slant * (rect.bottom() - y) / rect.height()
            };
            let band = vec![
                pos2(x(from, top), top),
                pos2(x(to, top), top),
                pos2(x(to, bottom), bottom),
                pos2(x(from, bottom), bottom),
            ];
            let visible = clip_to_convex(band, &outline);
            // A little stronger at the top than at the bottom.
            fan(&visible, |p| {
                let t = ((p.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                white(opacity * i * (1.0 - 0.5 * t))
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RADIUS: f32 = 8.0;

    fn button(width: f32, height: f32) -> Rect {
        Rect::from_min_size(pos2(10.0, 10.0), egui::vec2(width, height))
    }

    /// Every triangle of every mesh, with the color of its three corners.
    fn triangles(shapes: &[Shape]) -> Vec<[(Pos2, Color32); 3]> {
        let mut found = Vec::new();
        for shape in shapes {
            if let Shape::Mesh(mesh) = shape {
                for tri in mesh.indices.chunks(3) {
                    let vertex = |i: u32| {
                        let v = mesh.vertices[i as usize];
                        (v.pos, v.color)
                    };
                    found.push([vertex(tri[0]), vertex(tri[1]), vertex(tri[2])]);
                }
            }
        }
        found
    }

    /// What the gloss adds at `p`, as `(white, black)`: the layers are drawn on
    /// top of each other in order (source-over, on premultiplied colors), so
    /// `white + black` is how much of the button underneath is covered and
    /// `white` is the brightness that was added.
    fn sample(shapes: &[Shape], p: Pos2) -> (f32, f32) {
        let mut light = 0.0_f32; // brightness added so far
        let mut dark = 0.0_f32; // how much is blacked out so far
        for tri in triangles(shapes) {
            let [(a, ca), (b, cb), (c, cc)] = tri;
            let d = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
            if d.abs() < 1e-6 {
                continue;
            }
            let w1 = ((b.y - c.y) * (p.x - c.x) + (c.x - b.x) * (p.y - c.y)) / d;
            let w2 = ((c.y - a.y) * (p.x - c.x) + (a.x - c.x) * (p.y - c.y)) / d;
            let w3 = 1.0 - w1 - w2;
            if w1 < -1e-4 || w2 < -1e-4 || w3 < -1e-4 {
                continue;
            }
            let alpha = (w1 * ca.a() as f32 + w2 * cb.a() as f32 + w3 * cc.a() as f32) / 255.0;
            let brightness = (w1 * ca.r() as f32 + w2 * cb.r() as f32 + w3 * cc.r() as f32) / 255.0;
            // Premultiplied: white layers have r == a, black layers r == 0.
            let white_part = brightness;
            let black_part = alpha - brightness;
            // Source-over, tracking the two parts separately.
            light = light * (1.0 - alpha) + white_part;
            dark = dark * (1.0 - alpha) + black_part;
        }
        (light, dark)
    }

    /// Whether `p` is inside (or on) the convex `outline`.
    fn inside(outline: &[Pos2], p: Pos2) -> bool {
        !clip_to_convex(vec![p; 3], outline).is_empty()
    }

    fn all_styles() -> [GlossStyle; 3] {
        GlossStyle::all()
    }

    #[test]
    fn the_gloss_never_leaves_the_rounded_button() {
        // A wide nav button, the square add button and a smaller button.
        for rect in [button(180.0, 30.0), button(28.0, 28.0), button(120.0, 24.0)] {
            let outline = rounded_outline(rect, RADIUS, CORNER_SEGMENTS);
            for style in all_styles() {
                let layers = shapes(rect, RADIUS, style, 1.0);
                assert!(!layers.is_empty());
                for shape in &layers {
                    let points: Vec<Pos2> = match shape {
                        Shape::Mesh(mesh) => mesh.vertices.iter().map(|v| v.pos).collect(),
                        Shape::LineSegment { points, .. } => points.to_vec(),
                        other => panic!("unexpected shape {other:?}"),
                    };
                    for point in points {
                        assert!(
                            inside(&outline, point),
                            "{style:?}: {point:?} sticks out of {rect:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn clipping_cuts_a_band_to_the_outline() {
        let rect = button(100.0, 30.0);
        let outline = rounded_outline(rect, RADIUS, CORNER_SEGMENTS);
        // A band much bigger than the button becomes the button.
        let huge = vec![
            pos2(-100.0, -100.0),
            pos2(300.0, -100.0),
            pos2(300.0, 100.0),
            pos2(-100.0, 100.0),
        ];
        let area = |poly: &[Pos2]| -> f32 {
            poly.iter()
                .zip(poly.iter().cycle().skip(1))
                .map(|(a, b)| a.x * b.y - b.x * a.y)
                .sum::<f32>()
                .abs()
                / 2.0
        };
        let clipped = clip_to_convex(huge, &outline);
        assert!((area(&clipped) - area(&outline)).abs() < 1.0);
        // A band far away leaves nothing.
        let far = vec![
            pos2(500.0, 0.0),
            pos2(520.0, 0.0),
            pos2(520.0, 50.0),
            pos2(500.0, 50.0),
        ];
        assert!(clip_to_convex(far, &outline).len() < 3);
    }

    #[test]
    fn aqua_is_a_bright_top_highlight_with_a_glow_at_the_bottom() {
        let rect = button(160.0, 30.0);
        let layers = shapes(rect, RADIUS, GlossStyle::Aqua, 1.0);
        let at = |fx: f32, fy: f32| {
            sample(
                &layers,
                pos2(
                    rect.left() + rect.width() * fx,
                    rect.top() + rect.height() * fy,
                ),
            )
        };
        let (top, _) = at(0.5, 0.12);
        let (upper_middle, _) = at(0.5, 0.40);
        let (lower_middle, _) = at(0.5, 0.60);
        let (bottom, _) = at(0.5, 0.93);
        assert!(top > 0.55, "bright at the top: {top}");
        assert!(
            top > upper_middle && upper_middle > lower_middle,
            "fades down the highlight"
        );
        assert!(
            lower_middle < 0.08,
            "a dark gap below the highlight: {lower_middle}"
        );
        assert!(
            bottom > lower_middle + 0.15,
            "glow at the bottom edge: {bottom}"
        );
        // The highlight is inset, so the very edge of the button has none.
        let (edge, _) = at(0.005, 0.12);
        assert!(edge < 0.05);
    }

    #[test]
    fn glass_is_split_into_a_light_and_a_dark_half() {
        let rect = button(160.0, 30.0);
        let layers = shapes(rect, RADIUS, GlossStyle::Glass, 1.0);
        let at = |fx: f32, fy: f32| {
            sample(
                &layers,
                pos2(
                    rect.left() + rect.width() * fx,
                    rect.top() + rect.height() * fy,
                ),
            )
        };
        let (light_above, dark_above) = at(0.5, 0.40);
        let (light_below, dark_below) = at(0.5, 0.60);
        assert!(
            light_above > 0.18 && dark_above < 0.01,
            "top half is lighter"
        );
        assert!(
            dark_below > 0.10 && light_below < 0.01,
            "bottom half is darker"
        );
        // The change at the middle is sudden, not a gradual fade.
        assert!(light_above - light_below > 0.15);
        // The halves look the same all along the button (no sweep).
        let (left, _) = at(0.15, 0.30);
        let (right, _) = at(0.85, 0.30);
        assert!((left - right).abs() < 0.03);
    }

    #[test]
    fn streak_is_slanted_bands_of_light() {
        let rect = button(160.0, 30.0);
        let layers = shapes(rect, RADIUS, GlossStyle::Streak, 1.0);
        let row = |fy: f32| -> Vec<f32> {
            (0..32)
                .map(|n| {
                    let x = rect.left() + rect.width() * (n as f32 + 0.5) / 32.0;
                    sample(&layers, pos2(x, rect.top() + rect.height() * fy)).0
                })
                .collect()
        };
        let top = row(0.15);
        let bottom = row(0.85);

        // Light and dark stripes alternate along a row.
        let lit = top.iter().filter(|v| **v > 0.1).count();
        assert!(
            (6..=26).contains(&lit),
            "bands cover part of the row: {lit}/32"
        );
        assert!(top.iter().any(|v| *v < 0.01), "gaps between the bands");

        // The bands lean: lit positions move left from the top row to the bottom.
        let center_of_mass = |row: &[f32]| {
            let total: f32 = row.iter().sum();
            row.iter()
                .enumerate()
                .map(|(n, v)| n as f32 * v)
                .sum::<f32>()
                / total
        };
        assert!(
            center_of_mass(&top) > center_of_mass(&bottom) + 2.0,
            "slanted: {} vs {}",
            center_of_mass(&top),
            center_of_mass(&bottom)
        );
    }

    #[test]
    fn the_three_styles_look_completely_different() {
        let rect = button(160.0, 30.0);
        // A coarse picture of each style: its white and black amounts on a grid.
        let picture = |style| -> Vec<f32> {
            let layers = shapes(rect, RADIUS, style, 1.0);
            let mut values = Vec::new();
            for gy in 0..10 {
                for gx in 0..32 {
                    let p = pos2(
                        rect.left() + rect.width() * (gx as f32 + 0.5) / 32.0,
                        rect.top() + rect.height() * (gy as f32 + 0.5) / 10.0,
                    );
                    let (light, dark) = sample(&layers, p);
                    values.push(light - dark);
                }
            }
            values
        };
        let pictures = all_styles().map(picture);
        for a in 0..3 {
            for b in a + 1..3 {
                let difference: f32 = pictures[a]
                    .iter()
                    .zip(&pictures[b])
                    .map(|(x, y)| (x - y).abs())
                    .sum::<f32>()
                    / pictures[a].len() as f32;
                assert!(
                    difference > 0.08,
                    "{:?} and {:?} are too alike: {difference}",
                    all_styles()[a],
                    all_styles()[b]
                );
            }
        }
    }

    #[test]
    fn intensity_scales_the_gloss_and_zero_shows_nothing() {
        let rect = button(160.0, 30.0);
        let probe = pos2(rect.center().x, rect.top() + 4.0);
        for style in all_styles() {
            let strong = sample(&shapes(rect, RADIUS, style, 1.0), probe);
            let weak = sample(&shapes(rect, RADIUS, style, 0.4), probe);
            let none = sample(&shapes(rect, RADIUS, style, 0.0), probe);
            assert!(strong.0 > weak.0, "{style:?}");
            assert!(none.0 < 0.01 && none.1 < 0.01, "{style:?}: {none:?}");
        }
    }

    /// Writes pictures of the three looks over a blue button when the
    /// `GLOSS_PREVIEW_DIR` environment variable names a folder. Not a check,
    /// just a way to look at the result.
    #[test]
    fn write_previews_when_asked() {
        let Ok(dir) = std::env::var("GLOSS_PREVIEW_DIR") else {
            return;
        };
        let scale = 4.0;
        let rect = button(180.0, 30.0);
        let base_top = [58.0, 176.0, 240.0];
        let base_bottom = [10.0, 100.0, 190.0];
        let outline = rounded_outline(rect, RADIUS, CORNER_SEGMENTS);
        for style in all_styles() {
            let layers = shapes(rect, RADIUS, style, 1.0);
            let (w, h) = (
                ((rect.width() + 20.0) * scale) as u32,
                ((rect.height() + 20.0) * scale) as u32,
            );
            let image = image::RgbImage::from_fn(w, h, |x, y| {
                let p = pos2(x as f32 / scale, y as f32 / scale);
                if !inside(&outline, p) {
                    return image::Rgb([235, 240, 245]);
                }
                let t = ((p.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
                let (light, dark) = sample(&layers, p);
                let channel = |n: usize| {
                    let base = base_top[n] + (base_bottom[n] - base_top[n]) * t;
                    let v = base * (1.0 - light - dark) + 255.0 * light;
                    v.clamp(0.0, 255.0) as u8
                };
                image::Rgb([channel(0), channel(1), channel(2)])
            });
            image.save(format!("{dir}/{style:?}.png")).unwrap();
        }
    }
}
