//! Glossy button overlays.
//!
//! A theme can make buttons glossy (`"glossy": true`, see `THEMES.md`). The
//! gloss is a layer of translucent white (and a little black) drawn over a
//! button's accent gradient, so it works with any accent color. Six looks, each
//! built from different shapes:
//!
//! * **Aqua**: a bright, rounded highlight over the upper half plus a soft glow
//!   at the bottom edge, like a drop of water.
//! * **Glass**: the button is split at its middle into a lighter top half and a
//!   darker bottom half with a sharp edge between them.
//! * **Streak**: slanted bands of light sweeping across, like a reflection.
//! * **Orb**: a glass orb with a dark rim and a light ring inside it, a glossy
//!   cap over the top half whose lower edge sags in the middle, and a glow
//!   rising from the bottom.
//! * **Vista**: the same rim and ring, with the straight, horizontal split of
//!   the glass look: lighter above the line, a little darker below it.
//! * **Visor**: the same rim and ring, with a cap that follows the top edge and
//!   whose lower edge rises in a smooth hump in the middle.
//!
//! Everything stays inside the button's rounded outline, and the edges of the
//! shapes are soft (see `aa.rs`), not jagged.

use eframe::egui::epaint::{Mesh, WHITE_UV};
use eframe::egui::{self, pos2, Color32, Painter, Pos2, Rect, Shape};

use super::aa;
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

/// Adds a fan over the convex `points` to `mesh`, colored by `color_at`, with
/// a soft edge of width `feather`.
fn add_fan(mesh: &mut Mesh, points: &[Pos2], feather: f32, color_at: &impl Fn(Pos2) -> Color32) {
    aa::feathered_fan(mesh, points, feather, |p| (WHITE_UV, color_at(p)));
}

/// A fan of triangles over the convex `points`, colored by `color_at`. The
/// color has to change linearly with the position (a vertical or horizontal
/// gradient), which a fan reproduces exactly.
fn fan(points: &[Pos2], feather: f32, color_at: impl Fn(Pos2) -> Color32) -> Shape {
    let mut mesh = Mesh::default();
    add_fan(&mut mesh, points, feather, &color_at);
    Shape::mesh(mesh)
}

/// A radial glow: an ellipse around `center` with the radii `radius`, colored
/// by `color_at`, cut to the convex `clip`. The ellipse is cut into rings and
/// wedges and every piece into a small fan, so the color follows the position
/// closely even though it does not change linearly. The edge is not softened:
/// the pieces touch each other, and the glow ends under the ring of the orb.
fn radial(
    center: Pos2,
    radius: egui::Vec2,
    clip: &[Pos2],
    color_at: impl Fn(Pos2) -> Color32,
) -> Shape {
    const RINGS: usize = 6;
    const WEDGES: usize = 32;
    let point = |ring: usize, wedge: usize| {
        let along = ring as f32 / RINGS as f32;
        let angle = std::f32::consts::TAU * wedge as f32 / WEDGES as f32;
        pos2(
            center.x + radius.x * along * angle.cos(),
            center.y + radius.y * along * angle.sin(),
        )
    };
    let bounds = Rect::from_points(clip);
    let mut mesh = Mesh::default();
    for ring in 0..RINGS {
        for wedge in 0..WEDGES {
            let next = (wedge + 1) % WEDGES;
            // One quad of the grid, as the two triangles of its corners (the
            // innermost ring collapses to one triangle).
            let corners = [
                point(ring, wedge),
                point(ring + 1, wedge),
                point(ring + 1, next),
                point(ring, next),
            ];
            for triangle in [[0, 1, 2], [0, 2, 3]] {
                let piece: Vec<Pos2> = triangle.iter().map(|&n| corners[n]).collect();
                // Most pieces lie wholly inside or wholly outside of the glass
                // and need no cutting, which is by far the slowest step.
                if !Rect::from_points(&piece).intersects(bounds) {
                    continue;
                }
                if piece.iter().all(|p| inside_convex(clip, *p)) {
                    add_fan(&mut mesh, &piece, 0.0, &color_at);
                } else {
                    add_fan(&mut mesh, &clip_to_convex(piece, clip), 0.0, &color_at);
                }
            }
        }
    }
    Shape::mesh(mesh)
}

/// A rounded rectangle whose color fades from `top` to `bottom`.
fn rounded_fade(rect: Rect, radius: f32, feather: f32, top: Color32, bottom: Color32) -> Shape {
    let outline = rounded_outline(rect, radius, CORNER_SEGMENTS);
    fan(&outline, feather, |p| {
        blend(
            top,
            bottom,
            ((p.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0),
        )
    })
}

/// Whether `p` lies inside the convex polygon `polygon` (or on its edge).
fn inside_convex(polygon: &[Pos2], p: Pos2) -> bool {
    let area: f32 = polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum();
    let side = if area >= 0.0 { 1.0 } else { -1.0 };
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .all(|(a, b)| side * ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)) >= 1e-3)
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

/// The highest and lowest point of the convex `polygon` on the vertical line at
/// `x`, or `None` if the line misses it.
fn vertical_span(polygon: &[Pos2], x: f32) -> Option<(f32, f32)> {
    let mut span: Option<(f32, f32)> = None;
    for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        if (a.x - x) * (b.x - x) > 0.0 || (a.x - b.x).abs() < 1e-6 {
            continue;
        }
        let y = a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x);
        span = Some(match span {
            Some((low, high)) => (low.min(y), high.max(y)),
            None => (y, y),
        });
    }
    span
}

/// The left and right end of the convex `polygon` on the horizontal line at `y`.
fn horizontal_span(polygon: &[Pos2], y: f32) -> Option<(f32, f32)> {
    let flipped: Vec<Pos2> = polygon.iter().map(|p| pos2(p.y, p.x)).collect();
    vertical_span(&flipped, y)
}

/// The shapes of a glossy highlight over a button covering `rect` with corners
/// of `radius`. `intensity` (0 to 1) scales how strong the highlight is. The
/// edges are hard; see [`shapes_smooth`].
#[cfg(test)]
pub fn shapes(rect: Rect, radius: f32, style: GlossStyle, intensity: f32) -> Vec<Shape> {
    shapes_smooth(rect, radius, style, intensity, 0.0)
}

/// [`shapes`] with soft edges: `feather` is the width of the fade at the edge of
/// every shape, one pixel (`1 / pixels_per_point`) for smooth edges.
pub fn shapes_smooth(
    rect: Rect,
    radius: f32,
    style: GlossStyle,
    intensity: f32,
    feather: f32,
) -> Vec<Shape> {
    let i = intensity.clamp(0.0, 1.0);
    let f = feather.max(0.0);
    match style {
        GlossStyle::Aqua => aqua(rect, radius, i, f),
        GlossStyle::Glass => glass(rect, radius, i, f),
        GlossStyle::Streak => streak(rect, radius, i, f),
        GlossStyle::Orb => orb(rect, radius, i, f),
        GlossStyle::Vista => vista(rect, radius, i, f),
        GlossStyle::Visor => visor(rect, radius, i, f),
    }
}

/// How many steps the intensity is rounded to. Rounding it lets a button reuse
/// its geometry while a theme fades (the steps are far below what the eye sees).
const INTENSITY_STEPS: f32 = 64.0;

/// What a gloss looks like depends on all of this (but not on where the button
/// is, since the shapes are built at the origin and moved).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    width: u32,
    height: u32,
    radius: u32,
    style: GlossStyle,
    intensity: u32,
    feather: u32,
}

/// The finished gloss shapes of recently drawn buttons. Building the orb
/// styles takes milliseconds, which adds up to a slow frame when a dozen
/// buttons do it every time.
#[derive(Default)]
struct Cache {
    shapes: std::collections::HashMap<Key, std::sync::Arc<Vec<Shape>>>,
}

/// More entries than any theme needs at once (a handful of button sizes in a
/// few states); the cache starts over beyond it so it never grows without bound.
const CACHE_LIMIT: usize = 96;

/// The shapes for a button of `size`, from the cache when it has them.
fn cached_shapes(
    ctx: &egui::Context,
    size: egui::Vec2,
    radius: f32,
    style: GlossStyle,
    intensity: f32,
    feather: f32,
) -> std::sync::Arc<Vec<Shape>> {
    let steps = (intensity.clamp(0.0, 1.0) * INTENSITY_STEPS).round();
    let key = Key {
        width: size.x.to_bits(),
        height: size.y.to_bits(),
        radius: radius.to_bits(),
        style,
        intensity: steps as u32,
        feather: feather.to_bits(),
    };
    let cache = ctx.data_mut(|data| {
        data.get_temp_mut_or_insert_with(egui::Id::unique("media_tracker_gloss_cache"), || {
            std::sync::Arc::new(std::sync::Mutex::new(Cache::default()))
        })
        .clone()
    });
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(found) = cache.shapes.get(&key) {
        return found.clone();
    }
    if cache.shapes.len() >= CACHE_LIMIT {
        cache.shapes.clear();
    }
    let origin = Rect::from_min_size(Pos2::ZERO, size);
    let built = std::sync::Arc::new(shapes_smooth(
        origin,
        radius,
        style,
        steps / INTENSITY_STEPS,
        feather,
    ));
    cache.shapes.insert(key, built.clone());
    built
}

/// Draws the gloss over a button, with smooth edges. See [`shapes`].
///
/// The shapes are built once per size and look and then only moved into place.
pub fn paint(painter: &Painter, rect: Rect, radius: f32, style: GlossStyle, intensity: f32) {
    let feather = super::theme::feather(painter.ctx());
    let shapes = cached_shapes(
        painter.ctx(),
        rect.size(),
        radius,
        style,
        intensity,
        feather,
    );
    let offset = rect.min.to_vec2();
    for shape in shapes.iter() {
        let mut shape = shape.clone();
        shape.translate(offset);
        painter.add(shape);
    }
}

fn aqua(rect: Rect, radius: f32, i: f32, f: f32) -> Vec<Shape> {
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
        rounded_fade(glow, radius - 1.0, f, white(0.0), white(0.34 * i)),
        rounded_fade(
            highlight,
            (radius - 1.0).max(3.0),
            f,
            white(0.78 * i),
            white(0.10 * i),
        ),
    ]
}

fn glass(rect: Rect, radius: f32, i: f32, f: f32) -> Vec<Shape> {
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
        fan(&top_half, f, |p| {
            blend(
                white(0.36 * i),
                white(0.20 * i),
                ((p.y - rect.top()) / half_height).clamp(0.0, 1.0),
            )
        }),
        // Darker bottom half, darkest right below the edge.
        fan(&bottom_half, f, |p| {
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

fn streak(rect: Rect, radius: f32, i: f32, f: f32) -> Vec<Shape> {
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
            fan(&visible, f, |p| {
                let t = ((p.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                white(opacity * i * (1.0 - 0.5 * t))
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// The glass orbs: orb, vista and visor share a rim, a ring and a glow.
// ---------------------------------------------------------------------------

/// Width of the dark rim along the edge.
const RIM_WIDTH: f32 = 1.5;
/// How far inside the edge the light ring runs.
const RING_INSET: f32 = 2.0;
/// The glass starts inside the rim and the ring.
const GLASS_INSET: f32 = 2.6;
/// The highlights stay a little further in still.
const CAP_INSET: f32 = GLASS_INSET + 0.9;

/// The outline of the glass part of an orb.
fn glass_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    rounded_outline(
        rect.shrink(GLASS_INSET),
        radius - GLASS_INSET,
        CORNER_SEGMENTS,
    )
}

/// The area the highlights of an orb are cut to.
fn cap_area(rect: Rect, radius: f32) -> Vec<Pos2> {
    rounded_outline(rect.shrink(CAP_INSET), radius - CAP_INSET, CORNER_SEGMENTS)
}

/// `points` without repeats. A line made of repeated points makes egui draw
/// a long spike there: on a fully rounded end (a pill, a circle) the two
/// corner arcs meet in one point, which `rounded_outline` lists twice.
pub(super) fn distinct_points(points: Vec<Pos2>) -> Vec<Pos2> {
    super::aa::without_repeats(&points)
}

/// The dark rim along the edge and the thin light ring just inside it. Closed
/// lines, which egui draws with smooth edges.
fn rim_and_ring(rect: Rect, radius: f32, i: f32) -> [Shape; 2] {
    let rim = rect.shrink(RIM_WIDTH / 2.0);
    let ring = rect.shrink(RING_INSET);
    [
        Shape::closed_line(
            distinct_points(rounded_outline(
                rim,
                radius - RIM_WIDTH / 2.0,
                CORNER_SEGMENTS,
            )),
            egui::Stroke::new(RIM_WIDTH, black(0.55 * i)),
        ),
        Shape::closed_line(
            distinct_points(rounded_outline(ring, radius - RING_INSET, CORNER_SEGMENTS)),
            egui::Stroke::new(1.0, white(0.55 * i)),
        ),
    ]
}

/// A glow around the bottom middle of an orb: brightest at the middle of the
/// bottom edge and gone `reach` (a fraction of the height) above it.
fn bottom_glow(rect: Rect, glass: &[Pos2], strength: f32, reach: f32) -> Shape {
    let center = pos2(rect.center().x, rect.bottom() - 2.0);
    let radius_x = (rect.width() * 0.5).max(1.0);
    let radius_y = (rect.height() * reach).max(1.0);
    radial(center, egui::vec2(radius_x, radius_y), glass, |p| {
        let dx = (p.x - center.x) / radius_x;
        let dy = (p.y - center.y) / radius_y;
        let distance = (dx * dx + dy * dy).sqrt().min(1.0);
        white(strength * (1.0 - distance))
    })
}

/// The glass-orb look: from the outside in a dark rim, a thin light ring, and
/// then the glass itself with a bright glow that rises from the bottom
/// middle and a glossy cap over the top half whose lower edge curves down in
/// the middle, like a lens. Back to front: glow, cap, rim, ring.
fn orb(rect: Rect, radius: f32, i: f32, f: f32) -> Vec<Shape> {
    let glass = glass_outline(rect, radius);
    let (left, right) = (rect.left(), rect.right());
    let height = rect.height();

    // The cap: everything above a lower edge that sags in the middle.
    let edge_at_sides = rect.top() + height * 0.50;
    let sag = height * 0.14;
    let mut lens = vec![
        pos2(left - 1.0, rect.top() - 1.0),
        pos2(right + 1.0, rect.top() - 1.0),
    ];
    const STEPS: usize = 24;
    for step in 0..=STEPS {
        let t = step as f32 / STEPS as f32;
        lens.push(pos2(
            (right + 1.0) + (left - right - 2.0) * t,
            edge_at_sides + sag * (std::f32::consts::PI * t).sin(),
        ));
    }
    let cap_bottom = edge_at_sides + sag;
    let cap = fan(&clip_to_convex(lens, &cap_area(rect, radius)), f, |p| {
        let t = ((p.y - rect.top()) / (cap_bottom - rect.top()).max(1.0)).clamp(0.0, 1.0);
        blend(white(0.88 * i), white(0.08 * i), t)
    });

    let [rim, ring] = rim_and_ring(rect, radius, i);
    vec![bottom_glow(rect, &glass, 0.70 * i, 0.62), cap, rim, ring]
}

/// The Vista look: the rim and ring of the orb, a lighter top half and a
/// slightly darker bottom half split by a straight, horizontal line (like the
/// glass look, but inset in the rim), and a soft glow at the bottom. Back to
/// front: bottom half, glow, top half, line, rim, ring.
fn vista(rect: Rect, radius: f32, i: f32, f: f32) -> Vec<Shape> {
    let glass = glass_outline(rect, radius);
    let area = cap_area(rect, radius);
    let (left, right) = (rect.left() - 1.0, rect.right() + 1.0);
    let middle = rect.center().y;
    let half = (rect.height() / 2.0).max(1.0);

    let upper = clip_to_convex(
        vec![
            pos2(left, rect.top() - 1.0),
            pos2(right, rect.top() - 1.0),
            pos2(right, middle),
            pos2(left, middle),
        ],
        &area,
    );
    let lower = clip_to_convex(
        vec![
            pos2(left, middle),
            pos2(right, middle),
            pos2(right, rect.bottom() + 1.0),
            pos2(left, rect.bottom() + 1.0),
        ],
        &area,
    );

    let mut shapes = vec![
        fan(&lower, f, |p| {
            blend(
                black(0.16 * i),
                black(0.0),
                ((p.y - middle) / half).clamp(0.0, 1.0),
            )
        }),
        bottom_glow(rect, &glass, 0.42 * i, 0.5),
        fan(&upper, f, |p| {
            blend(
                white(0.66 * i),
                white(0.26 * i),
                ((p.y - rect.top()) / half).clamp(0.0, 1.0),
            )
        }),
    ];
    if let Some((from, to)) = horizontal_span(&area, middle) {
        shapes.push(Shape::line_segment(
            [pos2(from, middle), pos2(to, middle)],
            egui::Stroke::new(1.0, white(0.35 * i)),
        ));
    }
    shapes.extend(rim_and_ring(rect, radius, i));
    shapes
}

/// A band of mesh between two curves: for every x in `xs`, from `top(x)` down to
/// `bottom(x)`. Unlike a fan this works for shapes that are not convex. The
/// lower edge gets a soft fringe of width `feather`, and the band fades out
/// where it gets thinner than that, so it ends without a hard line.
fn band(
    xs: &[f32],
    top: impl Fn(f32) -> f32,
    bottom: impl Fn(f32) -> f32,
    feather: f32,
    color_at: impl Fn(Pos2) -> Color32,
) -> Shape {
    let mut mesh = Mesh::default();
    let columns = if feather > 0.0 { 3 } else { 2 };
    for &x in xs {
        let upper = top(x);
        let lower = bottom(x).max(upper);
        let thickness = lower - upper;
        let fade = if feather > 0.0 {
            (thickness / (2.0 * feather)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let solid_end = (lower - feather / 2.0).max(upper);
        for y in [upper, solid_end] {
            let pos = pos2(x, y);
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: WHITE_UV,
                color: color_at(pos).gamma_multiply(fade),
            });
        }
        if feather > 0.0 {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: pos2(x, lower + feather / 2.0),
                uv: WHITE_UV,
                color: Color32::TRANSPARENT,
            });
        }
    }
    for column in 0..xs.len().saturating_sub(1) {
        let a = (column * columns) as u32;
        let b = a + columns as u32;
        // The solid part: top and solid end of this column and the next.
        mesh.add_triangle(a, a + 1, b + 1);
        mesh.add_triangle(a, b + 1, b);
        if feather > 0.0 {
            // The fringe below it.
            mesh.add_triangle(a + 1, a + 2, b + 2);
            mesh.add_triangle(a + 1, b + 2, b + 1);
        }
    }
    Shape::mesh(mesh)
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The Visor look: the rim and ring of the orb, a glow at the bottom, and a cap
/// that follows the top edge. Its lower edge runs low at both sides and rises
/// in a smooth hump in the middle, like the brim of a visor. Back to front:
/// glow, cap, rim, ring.
fn visor(rect: Rect, radius: f32, i: f32, f: f32) -> Vec<Shape> {
    let glass = glass_outline(rect, radius);
    let area = cap_area(rect, radius);
    let height = rect.height();
    let left = area.iter().map(|p| p.x).fold(f32::MAX, f32::min);
    let right = area.iter().map(|p| p.x).fold(f32::MIN, f32::max);
    let width = (right - left).max(1.0);

    // The lower edge: `sides` at the ends, `hump` higher in the middle.
    let sides = rect.top() + height * 0.52;
    let hump = height * 0.14;
    let edge = |x: f32| {
        let u = (x - left) / width;
        let rise = smoothstep(0.10, 0.38, u) * (1.0 - smoothstep(0.62, 0.90, u));
        sides - hump * rise
    };

    const COLUMNS: usize = 64;
    let xs: Vec<f32> = (0..=COLUMNS)
        .map(|n| {
            // A hair inside the ends, so the vertical line still meets the outline.
            let t = n as f32 / COLUMNS as f32;
            left + 0.01 + (width - 0.02) * t
        })
        .collect();
    let top = |x: f32| vertical_span(&area, x).map_or(rect.top(), |span| span.0);
    let bottom = |x: f32| {
        let outline_bottom = vertical_span(&area, x).map_or(rect.top(), |span| span.1);
        edge(x).min(outline_bottom)
    };
    let cap = band(&xs, top, bottom, f, |p| {
        let t = ((p.y - rect.top()) / (sides - rect.top()).max(1.0)).clamp(0.0, 1.0);
        blend(white(0.85 * i), white(0.16 * i), t)
    });

    let [rim, ring] = rim_and_ring(rect, radius, i);
    vec![bottom_glow(rect, &glass, 0.62 * i, 0.62), cap, rim, ring]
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

    fn all_styles() -> [GlossStyle; 6] {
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
                        Shape::Path(path) => path.points.clone(),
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
    fn all_the_styles_look_completely_different() {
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
        let styles = all_styles();
        let pictures = styles.map(picture);
        for a in 0..pictures.len() {
            for b in a + 1..pictures.len() {
                let difference: f32 = pictures[a]
                    .iter()
                    .zip(&pictures[b])
                    .map(|(x, y)| (x - y).abs())
                    .sum::<f32>()
                    / pictures[a].len() as f32;
                // The glass orbs share a rim, a ring and a glow, so they only
                // differ in the highlight; everything else is a different look.
                let both_orbs = [styles[a], styles[b]].iter().all(|style| {
                    matches!(
                        style,
                        GlossStyle::Orb | GlossStyle::Vista | GlossStyle::Visor
                    )
                });
                let needed = if both_orbs { 0.04 } else { 0.08 };
                assert!(
                    difference > needed,
                    "{:?} and {:?} are too alike: {difference}",
                    styles[a],
                    styles[b]
                );
            }
        }
    }

    /// The closed lines of an orb: `(width, color)` of each.
    fn strokes(shapes: &[Shape]) -> Vec<(f32, Color32)> {
        shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Path(path) => match &path.stroke.color {
                    egui::epaint::ColorMode::Solid(color) => Some((path.stroke.width, *color)),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_orb_has_a_dark_rim_and_a_light_ring_inside_it() {
        let layers = shapes(button(60.0, 60.0), 30.0, GlossStyle::Orb, 1.0);
        let lines = strokes(&layers);
        assert_eq!(lines.len(), 2, "rim and ring");
        let (rim_width, rim) = lines[0];
        let (ring_width, ring) = lines[1];
        assert!(rim.r() == 0 && rim.a() > 100, "the rim is dark: {rim:?}");
        assert!(
            ring.r() > 100 && ring.a() > 100,
            "the ring is light: {ring:?}"
        );
        assert!(rim_width > ring_width, "the rim is the thicker line");

        // The ring lies inside the rim.
        let reach = |shape: &Shape| match shape {
            Shape::Path(path) => path
                .points
                .iter()
                .map(|p| (p.x - 40.0).abs().max((p.y - 40.0).abs()))
                .fold(0.0_f32, f32::max),
            _ => 0.0,
        };
        let paths: Vec<_> = layers
            .iter()
            .filter(|s| matches!(s, Shape::Path(_)))
            .collect();
        assert!(reach(paths[0]) > reach(paths[1]) + 1.0);
    }

    #[test]
    fn the_orb_has_a_curved_cap_over_the_top_and_a_glow_from_the_bottom() {
        let rect = button(120.0, 40.0);
        let layers = shapes(rect, 20.0, GlossStyle::Orb, 1.0);
        let at = |fx: f32, fy: f32| {
            sample(
                &layers,
                pos2(
                    rect.left() + rect.width() * fx,
                    rect.top() + rect.height() * fy,
                ),
            )
            .0
        };

        // The cap is bright at the top and fades towards its lower edge.
        assert!(at(0.5, 0.12) > 0.6, "bright cap: {}", at(0.5, 0.12));
        assert!(at(0.5, 0.12) > at(0.5, 0.40));
        // The glow is brightest at the bottom middle and weaker to the sides:
        // it is round, not a band.
        assert!(
            at(0.5, 0.88) > at(0.2, 0.88) + 0.12,
            "radial glow: {} vs {}",
            at(0.5, 0.88),
            at(0.2, 0.88)
        );
        assert!(at(0.5, 0.88) > at(0.5, 0.62), "stronger further down");

        // The cap's lower edge sags in the middle (the lens shape): the cap
        // mesh reaches further down at the center than at the sides.
        let Shape::Mesh(cap) = &layers[1] else {
            panic!("the second layer is the cap");
        };
        let lowest = |from: f32, to: f32| {
            cap.vertices
                .iter()
                .filter(|v| (from..=to).contains(&v.pos.x))
                .map(|v| v.pos.y)
                .fold(f32::MIN, f32::max)
        };
        let middle = rect.center().x;
        let sag =
            lowest(middle - 3.0, middle + 3.0) - lowest(rect.left() + 20.0, rect.left() + 26.0);
        assert!(sag > 2.0, "the lower edge curves down in the middle: {sag}");
    }

    #[test]
    fn a_big_radius_makes_the_orbs_circles() {
        // A 28 by 28 add button with a huge radius is a circle; every layer stays
        // inside it, and the corners of the square are cut away.
        let rect = button(28.0, 28.0);
        let circle = rounded_outline(rect, 100.0, CORNER_SEGMENTS);
        let corner = rect.left_top() + egui::vec2(1.0, 1.0);
        assert!(
            !inside(&circle, corner),
            "the corner of the square is cut off"
        );
        for style in [GlossStyle::Orb, GlossStyle::Vista, GlossStyle::Visor] {
            for shape in shapes(rect, 100.0, style, 1.0) {
                let points: Vec<Pos2> = match &shape {
                    Shape::Mesh(mesh) => mesh.vertices.iter().map(|v| v.pos).collect(),
                    Shape::LineSegment { points, .. } => points.to_vec(),
                    Shape::Path(path) => path.points.clone(),
                    other => panic!("unexpected shape {other:?}"),
                };
                for point in points {
                    assert!(
                        inside(&circle, point),
                        "{style:?}: {point:?} sticks out of the circle"
                    );
                }
            }
        }
    }

    #[test]
    fn square_corners_also_work_for_every_style() {
        // `border_radius: 0` is allowed; nothing may break or leave the button.
        let rect = button(100.0, 30.0);
        let outline = rounded_outline(rect, 0.0, CORNER_SEGMENTS);
        for style in all_styles() {
            for shape in shapes(rect, 0.0, style, 1.0) {
                let points: Vec<Pos2> = match &shape {
                    Shape::Mesh(mesh) => mesh.vertices.iter().map(|v| v.pos).collect(),
                    Shape::LineSegment { points, .. } => points.to_vec(),
                    Shape::Path(path) => path.points.clone(),
                    other => panic!("unexpected shape {other:?}"),
                };
                for point in points {
                    assert!(inside(&outline, point), "{style:?}: {point:?}");
                }
            }
        }
    }

    #[test]
    fn vista_has_a_straight_horizontal_split_inside_a_rim() {
        let rect = button(120.0, 40.0);
        let layers = shapes(rect, 20.0, GlossStyle::Vista, 1.0);
        let at = |fx: f32, fy: f32| {
            sample(
                &layers,
                pos2(
                    rect.left() + rect.width() * fx,
                    rect.top() + rect.height() * fy,
                ),
            )
        };
        // Lighter above the split, a little darker below it.
        let (light_above, dark_above) = at(0.5, 0.42);
        let (light_below, dark_below) = at(0.5, 0.58);
        assert!(light_above > 0.25 && dark_above < 0.01, "{light_above}");
        assert!(dark_below > 0.04, "darker below: {dark_below}");
        assert!(light_above > light_below + 0.1, "a sudden change");
        // The line is straight: the same change all along it.
        for fx in [0.3, 0.5, 0.7] {
            let (above, _) = at(fx, 0.45);
            let (below, _) = at(fx, 0.55);
            assert!(above - below > 0.1, "x {fx}: {above} vs {below}");
        }
        // The rim and the ring are there, as in the orb.
        assert_eq!(strokes(&layers).len(), 2);
    }

    #[test]
    fn visor_has_a_cap_whose_lower_edge_rises_in_the_middle() {
        let rect = button(120.0, 40.0);
        let layers = shapes(rect, 20.0, GlossStyle::Visor, 1.0);
        let Shape::Mesh(cap) = &layers[1] else {
            panic!("the second layer is the cap");
        };
        // How far down the cap reaches at `x`.
        let reach = |x: f32| {
            cap.vertices
                .iter()
                .filter(|v| (v.pos.x - x).abs() < 1.0 && v.color.a() > 0)
                .map(|v| v.pos.y)
                .fold(f32::MIN, f32::max)
        };
        let middle = reach(rect.center().x);
        let side = reach(rect.left() + 0.18 * rect.width());
        assert!(
            side > middle + 3.0,
            "the edge is lower at the sides ({side}) than in the middle ({middle})"
        );
        // The hump is smooth: no jump between neighbouring columns.
        let mut previous = reach(rect.left() + 12.0);
        let mut x = rect.left() + 13.0;
        while x < rect.right() - 12.0 {
            let here = reach(x);
            assert!(
                (here - previous).abs() < 1.5,
                "jump at {x}: {previous} -> {here}"
            );
            previous = here;
            x += 1.0;
        }
        // The cap hugs the top edge and is brightest there.
        let (top, _) = sample(&layers, pos2(rect.center().x, rect.top() + 4.0));
        let (low, _) = sample(
            &layers,
            pos2(
                rect.left() + 0.2 * rect.width(),
                rect.top() + 0.46 * rect.height(),
            ),
        );
        assert!(top > 0.6, "bright at the top: {top}");
        assert!(top > low, "fades towards the lower edge");
        assert_eq!(strokes(&layers).len(), 2, "rim and ring");
    }

    #[test]
    fn the_edges_of_every_style_are_soft_when_asked() {
        let rect = button(120.0, 40.0);
        for style in all_styles() {
            let layers = shapes_smooth(rect, 20.0, style, 1.0, 1.0);
            let mut fringes = 0;
            for shape in &layers {
                let Shape::Mesh(mesh) = shape else { continue };
                for vertex in &mesh.vertices {
                    // Nothing reaches further out than half a pixel past the
                    // button.
                    assert!(
                        rect.expand(0.6).contains(vertex.pos),
                        "{style:?}: {:?} is outside",
                        vertex.pos
                    );
                    if vertex.color.a() == 0 {
                        fringes += 1;
                    }
                }
            }
            assert!(fringes > 0, "{style:?} has hard edges");
        }
        // Without it nothing fades out at the edge.
        for style in all_styles() {
            for shape in shapes(rect, 20.0, style, 1.0) {
                let Shape::Mesh(mesh) = shape else { continue };
                // (Rings and glows fade to nothing on purpose; check the top
                // strip of the button, where only edges could be transparent.)
                assert!(mesh.vertices.iter().all(|v| v.pos.y > rect.top() - 0.01));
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

    /// How far `p` is from the closed line through `points`.
    fn distance_to_line(points: &[Pos2], p: Pos2) -> f32 {
        points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(a, b)| {
                let ab = *b - *a;
                let t = if ab.length_sq() > 0.0 {
                    ((p - *a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (p - (*a + ab * t)).length()
            })
            .fold(f32::MAX, f32::min)
    }

    /// Measures what drawing the gloss costs per button. Run with
    /// `cargo test gloss_timing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn gloss_timing() {
        let rect = Rect::from_min_size(pos2(8.0, 40.0), egui::vec2(180.0, 30.0));
        for style in GlossStyle::all() {
            let start = std::time::Instant::now();
            let runs = 200;
            for _ in 0..runs {
                std::hint::black_box(shapes_smooth(rect, 50.0, style, 0.9, 1.0));
            }
            let build = start.elapsed() / runs;
            let built = shapes_smooth(rect, 50.0, style, 0.9, 1.0);
            let start = std::time::Instant::now();
            for _ in 0..runs {
                let mut copy = built.clone();
                for shape in &mut copy {
                    shape.translate(egui::vec2(1.0, 2.0));
                }
                std::hint::black_box(copy);
            }
            let reuse = start.elapsed() / runs;
            let triangles: usize = built
                .iter()
                .map(|s| {
                    if let Shape::Mesh(m) = s {
                        m.indices.len() / 3
                    } else {
                        0
                    }
                })
                .sum();
            println!("{style:?}: build {build:?}, copy+move {reuse:?}, {triangles} triangles");
        }
    }

    /// The cached shapes, moved into place, are the same as building them there.
    #[test]
    fn cached_gloss_matches_building_it_in_place() {
        let ctx = egui::Context::default();
        let mut warmup = ctx.run_ui(egui::RawInput::default(), |_| {});
        warmup.textures_delta.clear();
        let size = egui::vec2(180.0, 30.0);
        let at = pos2(8.0, 40.3);
        for style in GlossStyle::all() {
            let direct = shapes_smooth(Rect::from_min_size(at, size), 15.0, style, 0.5, 1.0);
            // Twice: the second time comes out of the cache.
            for _ in 0..2 {
                let cached = cached_shapes(&ctx, size, 15.0, style, 0.5, 1.0);
                assert_eq!(cached.len(), direct.len(), "{style:?}");
                for (cached, direct) in cached.iter().zip(&direct) {
                    let mut moved = cached.clone();
                    moved.translate(at.to_vec2());
                    let (Shape::Mesh(a), Shape::Mesh(b)) = (&moved, direct) else {
                        assert_eq!(
                            std::mem::discriminant(&moved),
                            std::mem::discriminant(direct)
                        );
                        continue;
                    };
                    assert_eq!(a.vertices.len(), b.vertices.len(), "{style:?}");
                    for (x, y) in a.vertices.iter().zip(&b.vertices) {
                        assert!(x.pos.distance(y.pos) < 1e-3, "{style:?}");
                        // Moving changes the last bit of a position, so a color
                        // computed from it may differ by one level.
                        for (c, d) in x.color.to_array().iter().zip(y.color.to_array()) {
                            assert!(
                                c.abs_diff(d) <= 2,
                                "{style:?}: {:?} vs {:?}",
                                x.color,
                                y.color
                            );
                        }
                    }
                }
            }
        }
    }

    /// The cache never grows past its limit, however many sizes are drawn.
    #[test]
    fn the_cache_stays_small() {
        let ctx = egui::Context::default();
        let mut warmup = ctx.run_ui(egui::RawInput::default(), |_| {});
        warmup.textures_delta.clear();
        for width in 20..(20 + 3 * CACHE_LIMIT) {
            cached_shapes(
                &ctx,
                egui::vec2(width as f32, 28.0),
                14.0,
                GlossStyle::Aqua,
                0.5,
                1.0,
            );
        }
        let cache = ctx.data_mut(|d| {
            d.get_temp::<std::sync::Arc<std::sync::Mutex<Cache>>>(egui::Id::unique(
                "media_tracker_gloss_cache",
            ))
        });
        let len = cache.unwrap().lock().unwrap().shapes.len();
        assert!(len <= CACHE_LIMIT, "{len} entries");
    }

    /// Regression test: a stroke made of repeated points (a fully rounded end)
    /// used to make egui draw a spike up to 17 points long beside the button.
    #[test]
    fn the_gloss_never_reaches_beyond_the_button() {
        let ctx = egui::Context::default();
        let mut warmup = ctx.run_ui(egui::RawInput::default(), |_| {});
        warmup.textures_delta.clear();
        for ppp in [1.0_f32, 1.25, 1.5, 2.0] {
            for (w, h) in [(180.0_f32, 30.0_f32), (28.0, 28.0)] {
                for y0 in [40.0_f32, 40.3, 40.5, 40.7, 33.4] {
                    for style in GlossStyle::all() {
                        let rect = Rect::from_min_size(pos2(8.0, y0), egui::vec2(w, h));
                        let shapes = shapes_smooth(rect, 50.0, style, 0.9, 1.0 / ppp);
                        let clipped: Vec<_> = shapes
                            .into_iter()
                            .map(|shape| egui::epaint::ClippedShape {
                                clip_rect: Rect::EVERYTHING,
                                shape,
                                transform_after_tessellation: Default::default(),
                            })
                            .collect();
                        let prims = ctx.tessellate(clipped, ppp);
                        let mut worst = 0.0_f32;
                        for prim in prims {
                            if let egui::epaint::Primitive::Mesh(m) = prim.primitive {
                                for v in &m.vertices {
                                    let dx = (rect.left() - v.pos.x)
                                        .max(v.pos.x - rect.right())
                                        .max(0.0);
                                    let dy = (rect.top() - v.pos.y)
                                        .max(v.pos.y - rect.bottom())
                                        .max(0.0);
                                    worst = worst.max(dx.max(dy));
                                }
                            }
                        }
                        assert!(
                            worst <= 1.2,
                            "ppp {ppp} {w}x{h} y0 {y0} {style:?}: reaches {worst:.2} beyond the button"
                        );
                    }
                }
            }
        }
    }

    /// Writes pictures of the looks over a blue button when the
    /// `GLOSS_PREVIEW_DIR` environment variable names a folder: every style on a
    /// wide button, and the orb on a round add button. Not a check, just a way
    /// to look at the result.
    #[test]
    fn write_previews_when_asked() {
        let Ok(dir) = std::env::var("GLOSS_PREVIEW_DIR") else {
            return;
        };
        let scale = 4.0;
        let base_top = [58.0, 176.0, 240.0];
        let base_bottom = [10.0, 100.0, 190.0];
        let cases = [
            (GlossStyle::Aqua, 180.0, 30.0, RADIUS, "Aqua"),
            (GlossStyle::Glass, 180.0, 30.0, RADIUS, "Glass"),
            (GlossStyle::Streak, 180.0, 30.0, RADIUS, "Streak"),
            (GlossStyle::Orb, 180.0, 30.0, 15.0, "OrbPill"),
            (GlossStyle::Vista, 180.0, 30.0, 15.0, "VistaPill"),
            (GlossStyle::Visor, 180.0, 30.0, 15.0, "VisorPill"),
            (GlossStyle::Orb, 64.0, 64.0, 100.0, "OrbCircle"),
            (GlossStyle::Vista, 64.0, 64.0, 100.0, "VistaCircle"),
            (GlossStyle::Visor, 64.0, 64.0, 100.0, "VisorCircle"),
            (GlossStyle::Orb, 28.0, 28.0, 100.0, "OrbAdd"),
            (GlossStyle::Vista, 28.0, 28.0, 100.0, "VistaAdd"),
            (GlossStyle::Visor, 28.0, 28.0, 100.0, "VisorAdd"),
        ];
        for (style, width, height, radius, name) in cases {
            let rect = button(width, height);
            let outline = rounded_outline(rect, radius, CORNER_SEGMENTS);
            let layers = shapes_smooth(rect, radius, style, 1.0, 1.0);
            let (w, h) = (
                ((rect.width() + 20.0) * scale) as u32,
                ((rect.height() + 20.0) * scale) as u32,
            );
            let image = image::RgbImage::from_fn(w, h, |x, y| {
                let p = pos2(x as f32 / scale, y as f32 / scale);
                let backdrop = [235.0, 240.0, 245.0];
                let inside_button = inside(&outline, p);
                let t = ((p.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
                let mut color: [f32; 3] = if inside_button {
                    [0, 1, 2].map(|n| base_top[n] + (base_bottom[n] - base_top[n]) * t)
                } else {
                    backdrop
                };
                if inside_button {
                    let (light, dark) = sample(&layers, p);
                    color = color.map(|v| v * (1.0 - light - dark) + 255.0 * light);
                }
                // The closed lines (rim and ring), over everything else.
                for shape in &layers {
                    let Shape::Path(path) = shape else { continue };
                    let egui::epaint::ColorMode::Solid(line) = path.stroke.color else {
                        continue;
                    };
                    let cover = (path.stroke.width / 2.0 + 0.5 - distance_to_line(&path.points, p))
                        .clamp(0.0, 1.0);
                    let alpha = line.a() as f32 / 255.0 * cover;
                    let premultiplied = [line.r(), line.g(), line.b()].map(|v| v as f32 * cover);
                    color = [0, 1, 2].map(|n| premultiplied[n] + color[n] * (1.0 - alpha));
                }
                image::Rgb(color.map(|v| v.clamp(0.0, 255.0) as u8))
            });
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
    }
}
