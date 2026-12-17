//! Left navigation panel.

use std::f32::consts::{FRAC_PI_2, PI};

use eframe::egui;
use eframe::egui::epaint::{PathShape, PathStroke};

use crate::i18n::{self, t, Text};
use crate::models::{Language, MediaEntry, MediaType, View};
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use crate::ui::{aa, gloss};

/// Font size of the navigation buttons.
const BUTTON_SIZE: f32 = 17.0;
/// Size of the icon in front of a button's label.
const ICON_SIZE: f32 = 18.0;
/// Font size of the section titles ("Categories", "Preferences").
const TITLE_SIZE: f32 = 11.0;
/// Font size of the item counts shown at the right of a button.
const COUNT_SIZE: f32 = 14.0;
/// Space between a button's top / bottom edge and its content.
const PAD_Y: f32 = 6.0;
/// Space between a button's left / right edge and its content. Always double
/// the top / bottom padding.
const PAD_X: f32 = PAD_Y * 2.0;
/// Space between a button's icon and its label.
const ICON_GAP: f32 = 8.0;
/// Corner radius of the buttons when a theme does not set one.
#[cfg(test)]
const CORNER_RADIUS: f32 = crate::models::DEFAULT_BORDER_RADIUS as f32;
/// Thickness of the lighter border along the top of each button.
const BORDER_WIDTH: f32 = 1.0;
/// How opaque the border is at its strongest (the middle of the top edge).
const BORDER_OPACITY: f32 = 0.6;
/// How many straight pieces approximate one rounded corner.
pub(super) const CORNER_SEGMENTS: usize = 10;

/// How many items belong to `view`: everything for Browse, the matching
/// category for a category page, and 0 for pages that list nothing.
fn count_for(view: View, entries: &[MediaEntry]) -> usize {
    match view {
        View::Browse => entries.len(),
        View::Settings => 0,
        _ => MediaType::from_view(view)
            .map(|media_type| {
                entries
                    .iter()
                    .filter(|e| e.media_type == media_type)
                    .count()
            })
            .unwrap_or(0),
    }
}

/// Blend `a` towards `b` by `t` (0 gives `a`, 1 gives `b`).
fn mix(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    egui::Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

/// The points of a rounded rectangle, clockwise from the start of the top edge.
/// `radius` is limited to half of the shorter side.
pub(super) fn rounded_outline(rect: egui::Rect, radius: f32, segments: usize) -> Vec<egui::Pos2> {
    let radius = radius
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0);
    // (corner center, angle the corner's arc starts at). Screen y points down,
    // so the angles run clockwise.
    let corners = [
        (egui::pos2(rect.left() + radius, rect.top() + radius), PI),
        (
            egui::pos2(rect.right() - radius, rect.top() + radius),
            PI + FRAC_PI_2,
        ),
        (
            egui::pos2(rect.right() - radius, rect.bottom() - radius),
            0.0,
        ),
        (
            egui::pos2(rect.left() + radius, rect.bottom() - radius),
            FRAC_PI_2,
        ),
    ];

    let mut points = Vec::with_capacity(4 * (segments + 1));
    for (center, start) in corners {
        for step in 0..=segments {
            let angle = start + FRAC_PI_2 * step as f32 / segments as f32;
            points.push(center + radius * egui::vec2(angle.cos(), angle.sin()));
        }
    }
    points
}

/// Where `y` lies between the top (0) and the bottom (1) of `rect`.
fn vertical_position(rect: egui::Rect, y: f32) -> f32 {
    ((y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0)
}

/// A flat-colored, rounded mesh filling `rect` that fades from `top` to
/// `bottom`.
///
/// The vertices get egui's white texture coordinate. (Using other coordinates
/// makes the mesh sample the font texture, which mangles the colors.) The color
/// of every vertex only depends on its height, so the gradient is exactly
/// vertical. `feather` (one pixel is `1 / pixels_per_point`) softens the edge,
/// see [`aa::feathered_fan`]; 0 leaves it hard.
fn rounded_gradient_mesh(
    rect: egui::Rect,
    radius: f32,
    feather: f32,
    top: egui::Color32,
    bottom: egui::Color32,
) -> egui::epaint::Mesh {
    let outline = rounded_outline(rect, radius, CORNER_SEGMENTS);
    let mut mesh = egui::epaint::Mesh::default();
    // A fan of triangles around the center of the (convex) shape.
    aa::feathered_fan(&mut mesh, &outline, feather, |pos| {
        (
            egui::epaint::WHITE_UV,
            mix(top, bottom, vertical_position(rect, pos.y)),
        )
    });
    mesh
}

/// A border along the top edge only: the top-left corner, the straight top and
/// the top-right corner of the rounded rectangle. It is `color` at
/// `BORDER_OPACITY` along the top edge and fades out to nothing where the
/// corners bend down, so it has no hard ends. Drawn inside `rect`.
fn rounded_top_border(rect: egui::Rect, radius: f32, color: egui::Color32) -> egui::Shape {
    let inset = BORDER_WIDTH / 2.0;
    let line = rect.shrink(inset);
    let outline = rounded_outline(line, radius - inset, CORNER_SEGMENTS);
    // The outline starts at the left end of the top-left corner's arc; the
    // top-right corner's arc ends at index 2 * SEGMENTS + 1.
    let points = aa::without_repeats(&outline[..=2 * CORNER_SEGMENTS + 1]);
    let stroke = PathStroke::new_uv(BORDER_WIDTH, move |bounds, pos| {
        let away_from_top = vertical_position(bounds, pos.y);
        color.gamma_multiply(BORDER_OPACITY * (1.0 - away_from_top))
    });
    egui::Shape::Path(PathShape::line(points, stroke))
}

/// The accent gradient (start, end) of the active theme.
fn accent_gradient(ui: &egui::Ui) -> (egui::Color32, egui::Color32) {
    let start = ui.visuals().selection.bg_fill;
    // The system theme has no end color of its own; derive one.
    let end = theme::accent_end(ui.ctx()).unwrap_or_else(|| theme::derived_accent_end(start));
    (start, end)
}

/// How strongly the accent shows in a button: faint at rest, stronger under
/// the pointer and full for the selected page.
fn accent_strength(selected: bool, hovered: bool, pressed: bool) -> f32 {
    if selected {
        1.0
    } else if pressed {
        0.8
    } else if hovered {
        0.6
    } else {
        0.3
    }
}

/// The colors one navigation button is drawn with. The gradient runs from the
/// top of the button to its bottom.
struct ButtonStyle {
    top: egui::Color32,
    bottom: egui::Color32,
    border: egui::Color32,
    text: egui::Color32,
}

fn button_style(
    panel: egui::Color32,
    text: egui::Color32,
    (start, end): (egui::Color32, egui::Color32),
    strength: f32,
) -> ButtonStyle {
    let top = mix(panel, start, strength);
    let bottom = mix(panel, end, strength);
    // The border is a lighter version of the accent's start color.
    let light_start = mix(start, egui::Color32::WHITE, 0.45);
    ButtonStyle {
        top,
        bottom,
        border: mix(top, light_start, 0.7),
        // Strong accents need black or white text; faint ones keep the theme's.
        text: if strength >= 0.5 {
            theme::contrast_on(mix(top, bottom, 0.5))
        } else {
            text
        },
    }
}

/// The height of a button whose content is `content_height` tall: the content
/// plus the padding above and below it.
fn button_height(content_height: f32) -> f32 {
    content_height + 2.0 * PAD_Y
}

/// A navigation button: an icon, a label and an optional item count on the
/// right (left out when 0), on a rounded background with a vertical accent
/// gradient and a lighter, translucent border along its rounded top edge. Returns `true` when clicked.
fn nav_button(ui: &mut egui::Ui, selected: bool, icon: Icon, label: &str, count: usize) -> bool {
    let label_font = egui::FontId::proportional(BUTTON_SIZE);
    let icon_font = icons::font_id(ICON_SIZE);
    let content_height = ui
        .painter()
        .fonts_mut(|f| f.row_height(&label_font).max(f.row_height(&icon_font)));

    let size = egui::vec2(ui.available_width(), button_height(content_height));
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label)
    });
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let strength = accent_strength(
            selected,
            response.hovered(),
            response.is_pointer_button_down_on(),
        );
        let style = button_style(
            ui.visuals().panel_fill,
            ui.visuals().text_color(),
            accent_gradient(ui),
            strength,
        );
        let radius = theme::radius(ui.ctx());
        let feather = theme::feather(ui.ctx());
        let painter = ui.painter();

        // Gradient background, then the top border over it.
        painter.add(egui::Shape::mesh(rounded_gradient_mesh(
            rect,
            radius,
            feather,
            style.top,
            style.bottom,
        )));
        // Glossy themes put a highlight over the gradient.
        if let Some((gloss, amount)) = theme::gloss(ui.ctx()) {
            gloss::paint(
                painter,
                rect,
                radius,
                gloss,
                (0.65 + 0.35 * strength) * amount,
            );
        }
        painter.add(rounded_top_border(rect, radius, style.border));

        let icon_pos = rect.left_center() + egui::vec2(PAD_X, 0.0);
        painter.text(
            icon_pos,
            egui::Align2::LEFT_CENTER,
            icons::glyph(icon),
            icon_font,
            style.text,
        );
        painter.text(
            icon_pos + egui::vec2(ICON_SIZE + ICON_GAP, 0.0),
            egui::Align2::LEFT_CENTER,
            label,
            label_font,
            style.text,
        );
        if count > 0 {
            painter.text(
                rect.right_center() - egui::vec2(PAD_X, 0.0),
                egui::Align2::RIGHT_CENTER,
                count.to_string(),
                egui::FontId::proportional(COUNT_SIZE),
                if strength >= 0.5 {
                    style.text
                } else {
                    ui.visuals().weak_text_color()
                },
            );
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect,
                radius,
                egui::Stroke::new(1.5, style.text),
                egui::StrokeKind::Inside,
            );
        }
    }

    response.clicked()
}

/// How strongly the accent shows in the add button: always clearly, a little
/// more under the pointer.
fn add_button_strength(hovered: bool, pressed: bool) -> f32 {
    if pressed {
        0.75
    } else if hovered {
        1.0
    } else {
        0.9
    }
}

/// A button with an icon on a rounded accent gradient, like the navigation
/// buttons (and glossy when the theme is). Used for the add button when the
/// theme is glossy; other themes keep a normal button there.
pub fn accent_icon_button(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    icon: Icon,
    icon_size: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "+"));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let strength =
            add_button_strength(response.hovered(), response.is_pointer_button_down_on());
        let style = button_style(
            ui.visuals().panel_fill,
            ui.visuals().text_color(),
            accent_gradient(ui),
            strength,
        );
        let radius = theme::radius(ui.ctx());
        let feather = theme::feather(ui.ctx());
        let painter = ui.painter();
        painter.add(egui::Shape::mesh(rounded_gradient_mesh(
            rect,
            radius,
            feather,
            style.top,
            style.bottom,
        )));
        if let Some((gloss, amount)) = theme::gloss(ui.ctx()) {
            gloss::paint(
                painter,
                rect,
                radius,
                gloss,
                (0.65 + 0.35 * strength) * amount,
            );
        }
        painter.add(rounded_top_border(rect, radius, style.border));
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icons::glyph(icon),
            icons::font_id(icon_size),
            style.text,
        );
        if response.has_focus() {
            painter.rect_stroke(
                rect,
                radius,
                egui::Stroke::new(1.5, style.text),
                egui::StrokeKind::Inside,
            );
        }
    }
    response
}

/// A small section title with an icon, shown above a separator.
fn section_title(ui: &mut egui::Ui, icon: Icon, text: &str) {
    ui.label(
        egui::RichText::new(icons::with_text(icon, text))
            .strong()
            .size(TITLE_SIZE),
    );
    ui.separator();
}

/// Draws the left navigation bar and updates `current_view` when the user clicks.
pub fn show_nav(
    ui: &mut egui::Ui,
    current_view: &mut View,
    entries: &[MediaEntry],
    lang: Language,
) {
    egui::Panel::left("nav_panel")
        .exact_size(200.0)
        .resizable(false)
        .show(ui, |ui| {
            ui.add_space(8.0);

            // Browse
            let count = count_for(View::Browse, entries);
            if nav_button(
                ui,
                *current_view == View::Browse,
                icons::view_icon(View::Browse),
                t(lang, Text::Browse),
                count,
            ) {
                *current_view = View::Browse;
            }

            ui.add_space(16.0);

            // Categories
            section_title(ui, Icon::Layers, t(lang, Text::Categories));
            ui.add_space(4.0);

            for view in [
                View::Movies,
                View::Tv,
                View::Anime,
                View::Manga,
                View::VideoGames,
                View::Books,
                View::Comics,
            ] {
                let count = count_for(view, entries);
                if nav_button(
                    ui,
                    *current_view == view,
                    icons::view_icon(view),
                    i18n::view_label(lang, view),
                    count,
                ) {
                    *current_view = view;
                }
            }

            ui.add_space(16.0);

            // Preferences
            section_title(ui, Icon::SlidersHorizontal, t(lang, Text::Preferences));
            ui.add_space(4.0);

            if nav_button(
                ui,
                *current_view == View::Settings,
                icons::view_icon(View::Settings),
                t(lang, Text::Settings),
                0,
            ) {
                *current_view = View::Settings;
            }

            // Footer
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("by KaiGurke using AI").small().weak());
                ui.label(
                    egui::RichText::new(format!("Build v{}", env!("CARGO_PKG_VERSION")))
                        .small()
                        .weak(),
                );
                ui.add_space(8.0);
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Status, Theme};
    use eframe::egui::epaint::{ColorMode, Mesh};
    use std::sync::Arc;

    fn entry(media_type: MediaType) -> MediaEntry {
        MediaEntry::new("x", media_type, Status::Planned)
    }

    /// A context that has the Lucide font, like the running app.
    fn test_context() -> egui::Context {
        let ctx = egui::Context::default();
        icons::install(&ctx);
        // Hard edges: the tests look at the exact shape of the meshes.
        theme::set_feather(&ctx, 0.0);
        ctx
    }

    /// Everything the navigation bar drew in one frame.
    #[derive(Default)]
    struct Drawn {
        /// Background gradients, one per button.
        fills: Vec<Arc<Mesh>>,
        /// Borders, one per button.
        borders: Vec<PathShape>,
        /// Texts: (position of the galley, text, size of the galley).
        texts: Vec<(egui::Pos2, String, egui::Vec2)>,
    }

    fn collect(shape: &egui::Shape, out: &mut Drawn) {
        match shape {
            egui::Shape::Mesh(mesh) => out.fills.push(mesh.clone()),
            egui::Shape::Path(path) => out.borders.push(path.clone()),
            egui::Shape::Text(text) => {
                out.texts
                    .push((text.pos, text.galley.text().to_string(), text.galley.size()))
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
            _ => {}
        }
    }

    /// Runs frames of the navigation bar and returns what the last one drew.
    fn draw_nav(ctx: &egui::Context, view: View, entries: &[MediaEntry]) -> Drawn {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0));
        let mut view = view;
        let mut drawn = Drawn::default();
        // The first frame lays out with the freshly loaded fonts; draw twice so
        // the second is the settled one.
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                show_nav(ui, &mut view, entries, Language::English);
            });
            output.textures_delta.clear();
            drawn = Drawn::default();
            for clipped in &output.shapes {
                collect(&clipped.shape, &mut drawn);
            }
        }
        drawn
    }

    fn brightness(color: egui::Color32) -> u32 {
        color.r() as u32 + color.g() as u32 + color.b() as u32
    }

    fn border_color_at(border: &PathShape, y: f32) -> egui::Color32 {
        let bounds = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(10.0, 10.0));
        match &border.stroke.color {
            ColorMode::UV(callback) => callback(bounds, egui::pos2(5.0, y * 10.0)),
            ColorMode::Solid(color) => *color,
        }
    }

    fn color(rgb: [u8; 3]) -> egui::Color32 {
        egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2])
    }

    #[test]
    fn horizontal_padding_is_double_the_vertical_padding() {
        assert_eq!(PAD_X, 2.0 * PAD_Y);
        // The button is its content plus the padding above and below.
        assert_eq!(button_height(20.0), 20.0 + 2.0 * PAD_Y);
    }

    #[test]
    fn drawn_buttons_have_the_requested_padding() {
        let ctx = test_context();
        // One anime entry: Browse and Anime both show a count.
        let entries = vec![entry(MediaType::Anime)];
        let drawn = draw_nav(&ctx, View::Browse, &entries);

        // The first fill is the Browse button.
        let button = drawn.fills[0].calc_bounds();
        let find = |text: &str| {
            drawn
                .texts
                .iter()
                .find(|(_, t, _)| t == text)
                .unwrap_or_else(|| panic!("{text:?} was not drawn"))
        };
        let (label_pos, _, label_size) = find("Browse");
        let (icon_pos, _, icon_size) = find(&icons::glyph(Icon::LayoutGrid).to_string());
        let (count_pos, _, count_size) = find("1");

        // Left: the icon starts one horizontal padding from the edge.
        assert!((icon_pos.x - button.left() - PAD_X).abs() < 0.01);
        // Right: the count ends one horizontal padding from the edge.
        assert!((button.right() - (count_pos.x + count_size.x) - PAD_X).abs() < 0.5);
        // The label follows the icon.
        assert!(label_pos.x > icon_pos.x + icon_size.x - 0.01);

        // Top and bottom: the tallest content is one vertical padding away
        // from the top and bottom edge, which is half the horizontal padding.
        let content = label_size.y.max(icon_size.y);
        let vertical = (button.height() - content) / 2.0;
        assert!(
            // Galleys are sized to whole pixels, so allow a fraction of a pixel.
            (vertical - PAD_Y).abs() < 0.5,
            "vertical padding {vertical}"
        );
        assert!((PAD_X - 2.0 * vertical).abs() < 1.0);
    }

    #[test]
    fn rounded_outline_cuts_the_corners_and_stays_inside() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(100.0, 30.0));
        let points = rounded_outline(rect, 8.0, CORNER_SEGMENTS);
        assert_eq!(points.len(), 4 * (CORNER_SEGMENTS + 1));

        for corner in [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ] {
            assert!(
                points.iter().all(|p| p.distance(corner) > 2.0),
                "the corner {corner:?} must be rounded off"
            );
        }
        // Points on the straight edges and everything within the rectangle.
        let bounds = egui::Rect::from_points(&points);
        assert!((bounds.left() - rect.left()).abs() < 0.001);
        assert!((bounds.right() - rect.right()).abs() < 0.001);
        assert!((bounds.top() - rect.top()).abs() < 0.001);
        assert!((bounds.bottom() - rect.bottom()).abs() < 0.001);
    }

    #[test]
    fn rounded_outline_limits_the_radius_to_half_the_height() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 10.0));
        let points = rounded_outline(rect, 50.0, CORNER_SEGMENTS);
        let bounds = egui::Rect::from_points(&points);
        assert!(rect.contains_rect(bounds.shrink(0.001)));
    }

    #[test]
    fn gradient_mesh_fades_from_top_to_bottom_without_sampling_the_font_texture() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(100.0, 30.0));
        let red = egui::Color32::from_rgb(200, 0, 0);
        let blue = egui::Color32::from_rgb(0, 0, 200);
        let mesh = rounded_gradient_mesh(rect, CORNER_RADIUS, 0.0, red, blue);

        assert_eq!(mesh.indices.len() % 3, 0);
        assert!(mesh.calc_bounds().min.distance(rect.min) < 0.001);
        assert!(mesh.calc_bounds().max.distance(rect.max) < 0.001);
        for vertex in &mesh.vertices {
            assert_eq!(
                vertex.uv,
                egui::epaint::WHITE_UV,
                "every vertex must use the white texel, or the font atlas tints the gradient"
            );
        }

        // Start color at the top edge, end color at the bottom edge...
        for vertex in &mesh.vertices {
            if (vertex.pos.y - rect.top()).abs() < 0.001 {
                assert_eq!(vertex.color, red);
            }
            if (vertex.pos.y - rect.bottom()).abs() < 0.001 {
                assert_eq!(vertex.color, blue);
            }
        }
        // ...and the color only depends on the height: the gradient is vertical.
        for a in &mesh.vertices {
            for b in &mesh.vertices {
                if (a.pos.y - b.pos.y).abs() < 0.001 {
                    assert_eq!(a.color, b.color, "same height, same color");
                }
            }
        }
        // Lower vertices are further along the fade.
        let upper = mesh
            .vertices
            .iter()
            .find(|v| v.pos.y < rect.top() + 3.0)
            .unwrap();
        let lower = mesh
            .vertices
            .iter()
            .find(|v| v.pos.y > rect.bottom() - 3.0)
            .unwrap();
        assert!(upper.color.r() > lower.color.r());
        assert!(upper.color.b() < lower.color.b());
    }

    #[test]
    fn gradient_mesh_triangles_cover_the_whole_shape() {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 30.0));
        let mesh = rounded_gradient_mesh(
            rect,
            CORNER_RADIUS,
            0.0,
            egui::Color32::RED,
            egui::Color32::BLUE,
        );

        let area: f32 = mesh
            .indices
            .chunks(3)
            .map(|tri| {
                let a = mesh.vertices[tri[0] as usize].pos;
                let b = mesh.vertices[tri[1] as usize].pos;
                let c = mesh.vertices[tri[2] as usize].pos;
                ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs() / 2.0
            })
            .sum();
        // A rectangle with four rounded corners of radius r has an area of
        // w*h - (4 - pi) * r^2; the polygon is slightly smaller than the exact curve.
        let exact = 100.0 * 30.0 - (4.0 - PI) * CORNER_RADIUS * CORNER_RADIUS;
        assert!(
            area <= exact + 0.01 && area > exact - 3.0,
            "area {area} vs {exact}"
        );
    }

    #[test]
    fn every_nav_button_has_a_rounded_gradient_and_a_faint_top_border() {
        let ctx = test_context();
        let drawn = draw_nav(&ctx, View::Browse, &[]);

        // Browse + 7 categories + Settings = 9 buttons.
        assert_eq!(drawn.fills.len(), 9, "one gradient per button");
        assert_eq!(drawn.borders.len(), 9, "one border per button");

        for (fill, border) in drawn.fills.iter().zip(&drawn.borders) {
            let bounds = fill.calc_bounds();
            // The corners are cut off: no vertex sits in a corner of the button.
            for corner in [
                bounds.left_top(),
                bounds.right_top(),
                bounds.right_bottom(),
                bounds.left_bottom(),
            ] {
                assert!(fill.vertices.iter().all(|v| v.pos.distance(corner) > 2.0));
            }

            // The gradient runs from the top to the bottom.
            let top = fill
                .vertices
                .iter()
                .find(|v| v.pos.y == bounds.top())
                .unwrap()
                .color;
            let bottom = fill
                .vertices
                .iter()
                .find(|v| v.pos.y == bounds.bottom())
                .unwrap()
                .color;
            assert_ne!(top, bottom, "must be a gradient");

            // The border is an open line along the top only: it stays in the
            // upper half of the button, spans its width and is lighter than
            // the fill, but translucent.
            assert!(!border.closed);
            let outline = egui::Rect::from_points(&border.points);
            assert!(
                bounds.contains_rect(outline.shrink(0.01)),
                "border inside button"
            );
            assert!((outline.width() - (bounds.width() - BORDER_WIDTH)).abs() < 0.01);
            assert!(outline.bottom() <= bounds.top() + CORNER_RADIUS + 0.01);
            assert!(border.points.iter().all(|p| p.y < bounds.center().y));

            let at_top = border_color_at(border, 0.0);
            let at_end = border_color_at(border, 1.0);
            assert!(
                at_top.a() > 0 && at_top.a() < 255,
                "translucent: {at_top:?}"
            );
            assert!(
                (at_top.a() as f32 - BORDER_OPACITY * 255.0).abs() < 2.0,
                "opacity {at_top:?}"
            );
            assert!(at_end.a() <= 1, "fades out where the corners bend down");
            assert!(brightness(at_top) > 0);
        }
    }

    #[test]
    fn buttons_have_a_soft_edge_unless_it_is_turned_off() {
        // A normal context: one pixel of fringe.
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let drawn = draw_nav(&ctx, View::Browse, &[]);
        for fill in &drawn.fills {
            assert!(fill.vertices.iter().any(|v| v.color.a() == 0), "a fringe");
            assert!(
                fill.vertices.iter().any(|v| v.color.a() == 255),
                "a solid part"
            );
        }
        // The fringe sticks out half a pixel, the solid part stays inside.
        let rect = drawn.fills[0].calc_bounds().shrink(0.5);
        for vertex in &drawn.fills[0].vertices {
            if vertex.color.a() == 255 {
                assert!(rect.expand(0.01).contains(vertex.pos), "{:?}", vertex.pos);
            }
        }

        // Turned off, every vertex is solid.
        let drawn = draw_nav(&test_context(), View::Browse, &[]);
        assert!(drawn
            .fills
            .iter()
            .all(|fill| fill.vertices.iter().all(|v| v.color.a() == 255)));
    }

    #[test]
    fn selected_button_shows_the_full_accent_gradient_from_top_to_bottom() {
        let ctx = test_context();
        theme::apply(&ctx, Some(Theme::dark()));
        let drawn = draw_nav(&ctx, View::Browse, &[]);
        let theme = Theme::dark();

        // The first gradient drawn is the Browse button, which is selected.
        let browse = &drawn.fills[0];
        let bounds = browse.calc_bounds();
        let at = |y: f32| {
            browse
                .vertices
                .iter()
                .find(|v| v.pos.y == y)
                .map(|v| v.color)
                .unwrap()
        };
        assert_eq!(at(bounds.top()), color(theme.accent));
        assert_eq!(
            at(bounds.bottom()),
            color(theme.accent_end),
            "the bottom of the gradient is the theme's end color"
        );

        // Unselected buttons only show a faint version of it.
        let movies = &drawn.fills[1];
        let movies_top = movies
            .vertices
            .iter()
            .find(|v| v.pos.y == movies.calc_bounds().top())
            .unwrap()
            .color;
        assert_ne!(movies_top, color(theme.accent));
        assert!(brightness(movies_top) < brightness(color(theme.accent)));
    }

    #[test]
    fn every_button_shows_its_icon() {
        let ctx = test_context();
        let drawn = draw_nav(&ctx, View::Browse, &[]);

        for view in [
            View::Browse,
            View::Movies,
            View::Tv,
            View::Anime,
            View::Manga,
            View::VideoGames,
            View::Books,
            View::Comics,
            View::Settings,
        ] {
            let glyph = icons::glyph(icons::view_icon(view)).to_string();
            assert!(
                drawn.texts.iter().any(|(_, text, _)| *text == glyph),
                "no icon drawn for a page"
            );
        }
    }

    #[test]
    fn button_text_stays_readable_on_the_accent() {
        let panel = egui::Color32::from_rgb(20, 20, 30);
        let text = egui::Color32::from_rgb(230, 230, 230);
        let bright = (
            egui::Color32::from_rgb(250, 250, 120),
            egui::Color32::from_rgb(250, 200, 120),
        );
        let dark = (
            egui::Color32::from_rgb(10, 20, 80),
            egui::Color32::from_rgb(40, 20, 100),
        );
        assert_eq!(
            button_style(panel, text, bright, 1.0).text,
            egui::Color32::BLACK
        );
        assert_eq!(
            button_style(panel, text, dark, 1.0).text,
            egui::Color32::WHITE
        );
        // Faint (unselected) buttons keep the theme's text color.
        assert_eq!(button_style(panel, text, bright, 0.3).text, text);
    }

    #[test]
    fn counts_books_and_comics() {
        let entries = vec![
            entry(MediaType::Book),
            entry(MediaType::Book),
            entry(MediaType::Book),
            entry(MediaType::Comic),
        ];

        assert_eq!(count_for(View::Books, &entries), 3);
        assert_eq!(count_for(View::Comics, &entries), 1);
        assert_eq!(count_for(View::Browse, &entries), 4);
        assert_eq!(count_for(View::Manga, &entries), 0);
    }

    #[test]
    fn counts_total_and_per_category() {
        let entries = vec![
            entry(MediaType::Anime),
            entry(MediaType::Anime),
            entry(MediaType::Movie),
            entry(MediaType::VideoGame),
        ];

        assert_eq!(count_for(View::Browse, &entries), 4);
        assert_eq!(count_for(View::Anime, &entries), 2);
        assert_eq!(count_for(View::Movies, &entries), 1);
        assert_eq!(count_for(View::VideoGames, &entries), 1);
        // Categories with no items count 0, which the nav hides.
        assert_eq!(count_for(View::Tv, &entries), 0);
        assert_eq!(count_for(View::Manga, &entries), 0);
        assert_eq!(count_for(View::Settings, &entries), 0);
    }

    #[test]
    fn empty_list_counts_zero_everywhere() {
        assert_eq!(count_for(View::Browse, &[]), 0);
        assert_eq!(count_for(View::Anime, &[]), 0);
    }
}
