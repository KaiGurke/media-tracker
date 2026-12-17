//! The background of the entry cards: a color or gradient with an opacity, and
//! optionally the blurred background picture showing through it (frosted
//! glass).

use eframe::egui::epaint::{Mesh, TextureId, WHITE_UV};
use eframe::egui::{self, Color32, Pos2, Rect, Shape};

use crate::background::cover_rect;
use crate::models::{CardStyle, GradientDirection};

use super::aa;
use super::nav::{rounded_outline, CORNER_SEGMENTS};

/// The page's background picture, blurred, to show through a see-through card.
pub struct Frost {
    pub texture: TextureId,
    /// Size of the texture, to lay it out over the window like the page picture.
    pub texture_size: egui::Vec2,
    /// The whole window; the picture covers it (see [`cover_rect`]).
    pub window: Rect,
    /// How dark the page picture is dimmed, 0 to 1.
    pub dim: f32,
    /// How visible the picture is, 0 to 1 (less while it fades in or out).
    pub alpha: f32,
}

/// Where `pos` lies along the gradient of a card at `rect`: 0 at the start
/// color, 1 at the end color.
fn gradient_position(rect: Rect, direction: GradientDirection, pos: Pos2) -> f32 {
    let across = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
    let down = ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
    match direction {
        GradientDirection::Vertical => down,
        GradientDirection::Horizontal => across,
        GradientDirection::Diagonal => (across + down) / 2.0,
    }
}

/// The card color at a gradient position, with its opacity.
fn color_at(style: &CardStyle, t: f32) -> Color32 {
    let channel = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        channel(style.color[0], style.color_end[0]),
        channel(style.color[1], style.color_end[1]),
        channel(style.color[2], style.color_end[2]),
        style.opacity,
    )
}

/// A fan of triangles over the rounded `rect`, with a soft edge `feather` wide.
/// `vertex` gives the texture coordinate and color of every point; the shape is
/// convex, so a fan covers it.
fn fan(
    rect: Rect,
    radius: f32,
    feather: f32,
    texture: Option<TextureId>,
    vertex: impl Fn(Pos2) -> (Pos2, Color32),
) -> Mesh {
    let outline = rounded_outline(rect, radius, CORNER_SEGMENTS);
    let mut mesh = match texture {
        Some(id) => Mesh::with_texture(id),
        None => Mesh::default(),
    };
    aa::feathered_fan(&mut mesh, &outline, feather, |pos| {
        let (uv, color) = vertex(pos);
        // Without a texture the vertices must point at egui's white pixel, or
        // the mesh would sample the font texture.
        (if texture.is_some() { uv } else { WHITE_UV }, color)
    });
    mesh
}

/// The shapes that make up the background of a card at `rect`, back to front:
/// the blurred picture (if the card is see-through and there is one), the same
/// dimming the page has, and the card color.
///
/// Every layer is a mesh whose vertex colors only depend on the position, so a
/// gradient is exact: a fan of triangles reproduces any linear gradient. The
/// edges are soft, `feather` wide (one pixel is `1 / pixels_per_point`).
pub fn shapes(
    rect: Rect,
    radius: f32,
    feather: f32,
    style: &CardStyle,
    frost: Option<&Frost>,
) -> Vec<Shape> {
    let mut shapes = Vec::new();
    if rect.width() < 1.0 || rect.height() < 1.0 {
        return shapes;
    }

    if let Some(frost) = frost.filter(|_| style.is_see_through()) {
        let cover = cover_rect(frost.window, frost.texture_size);
        let tint = Color32::from_white_alpha((frost.alpha.clamp(0.0, 1.0) * 255.0).round() as u8);
        shapes.push(Shape::mesh(fan(
            rect,
            radius,
            feather,
            Some(frost.texture),
            |pos| {
                let uv = Pos2::new(
                    (pos.x - cover.left()) / cover.width(),
                    (pos.y - cover.top()) / cover.height(),
                );
                (uv, tint)
            },
        )));
        let dim = frost.dim.clamp(0.0, 1.0) * frost.alpha.clamp(0.0, 1.0);
        if dim > 0.0 {
            let shade = Color32::from_black_alpha((dim * 255.0).round() as u8);
            shapes.push(Shape::mesh(fan(rect, radius, feather, None, |pos| {
                (pos, shade)
            })));
        }
    }

    if style.opacity > 0 {
        shapes.push(Shape::mesh(fan(rect, radius, feather, None, |pos| {
            let t = gradient_position(rect, style.direction, pos);
            (pos, color_at(style, t))
        })));
    }
    shapes
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    fn style(opacity: u8) -> CardStyle {
        CardStyle {
            color: [200, 0, 0],
            color_end: [0, 0, 200],
            direction: GradientDirection::Vertical,
            opacity,
            blur: 10,
            radius: None,
        }
    }

    fn mesh(shape: &Shape) -> &Mesh {
        match shape {
            Shape::Mesh(mesh) => mesh,
            other => panic!("expected a mesh, got {other:?}"),
        }
    }

    const RADIUS: f32 = 8.0;

    const RECT: Rect = Rect {
        min: pos2(10.0, 20.0),
        max: pos2(210.0, 120.0),
    };

    fn frost(alpha: f32, dim: f32) -> Frost {
        Frost {
            texture: TextureId::User(7),
            texture_size: vec2(400.0, 200.0),
            window: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
            dim,
            alpha,
        }
    }

    /// The color of the vertex nearest to `pos`.
    fn color_near(mesh: &Mesh, pos: Pos2) -> Color32 {
        mesh.vertices
            .iter()
            .min_by(|a, b| {
                a.pos
                    .distance(pos)
                    .partial_cmp(&b.pos.distance(pos))
                    .unwrap()
            })
            .unwrap()
            .color
    }

    #[test]
    fn a_solid_card_is_one_flat_color() {
        let solid = CardStyle::solid([40, 50, 60]);
        let shapes = shapes(RECT, RADIUS, 0.0, &solid, None);
        assert_eq!(shapes.len(), 1);
        let mesh = mesh(&shapes[0]);
        assert_eq!(mesh.texture_id, TextureId::default());
        assert!(mesh
            .vertices
            .iter()
            .all(|v| v.color == Color32::from_rgb(40, 50, 60)));
        // It samples egui's white pixel, not the font texture.
        assert!(mesh.vertices.iter().all(|v| v.uv == egui::epaint::WHITE_UV));
    }

    #[test]
    fn a_vertical_gradient_runs_from_top_to_bottom() {
        let shapes = shapes(RECT, RADIUS, 0.0, &style(255), None);
        let mesh = mesh(&shapes[0]);
        // The straight top and bottom edges have no vertices in the middle, only
        // where the corners start.
        let left = RECT.left() + RADIUS;
        let top = color_near(mesh, pos2(left, RECT.top()));
        let bottom = color_near(mesh, pos2(left, RECT.bottom()));
        assert!(top.r() > 190 && top.b() < 15, "red at the top: {top:?}");
        assert!(
            bottom.b() > 190 && bottom.r() < 15,
            "blue at the bottom: {bottom:?}"
        );
        // Same height, same color, whatever the horizontal position.
        assert_eq!(
            color_near(mesh, pos2(RECT.left() + RADIUS, RECT.top())),
            color_near(mesh, pos2(RECT.right() - RADIUS, RECT.top())),
        );
    }

    #[test]
    fn the_gradient_direction_is_honored() {
        let corner = |direction, pos| {
            let style = CardStyle {
                direction,
                ..style(255)
            };
            let shapes = shapes(RECT, RADIUS, 0.0, &style, None);
            color_near(mesh(&shapes[0]), pos)
        };
        let top_left = RECT.left_top();
        let top_right = RECT.right_top();
        let bottom_right = RECT.right_bottom();

        // Horizontal: the top right is already at the end color.
        let h = corner(GradientDirection::Horizontal, top_right);
        assert!(h.b() > 190 && h.r() < 15, "{h:?}");
        assert_eq!(
            corner(GradientDirection::Horizontal, top_left).r(),
            corner(GradientDirection::Horizontal, RECT.left_bottom()).r(),
        );
        // Diagonal: the start is the top left, the end the bottom right, and the
        // other two corners are halfway.
        let start = corner(GradientDirection::Diagonal, top_left);
        let end = corner(GradientDirection::Diagonal, bottom_right);
        let middle = corner(GradientDirection::Diagonal, top_right);
        assert!(start.r() > 190 && end.b() > 190);
        assert!((90..=110).contains(&middle.r()), "halfway: {middle:?}");
    }

    #[test]
    fn opacity_applies_to_the_whole_gradient() {
        let shapes = shapes(RECT, RADIUS, 0.0, &style(100), None);
        let mesh = mesh(&shapes[0]);
        assert!(mesh.vertices.iter().all(|v| v.color.a() == 100));
        // Fully see-through cards draw nothing of their own.
        assert!(super::shapes(RECT, RADIUS, 0.0, &style(0), None).is_empty());
    }

    #[test]
    fn frosted_cards_show_the_blurred_picture_where_the_page_has_it() {
        let frost = frost(1.0, 0.5);
        let layers = shapes(RECT, RADIUS, 0.0, &style(120), Some(&frost));
        assert_eq!(layers.len(), 3, "picture, dimming, color");

        let picture = mesh(&layers[0]);
        assert_eq!(picture.texture_id, frost.texture);
        let cover = cover_rect(frost.window, frost.texture_size);
        for vertex in &picture.vertices {
            // The same spot of the picture as the page shows there.
            let wanted = pos2(
                (vertex.pos.x - cover.left()) / cover.width(),
                (vertex.pos.y - cover.top()) / cover.height(),
            );
            assert!(vertex.uv.distance(wanted) < 1e-4, "{:?}", vertex);
            assert_eq!(vertex.color, Color32::WHITE);
        }
        // Dimmed like the page: black at half strength.
        let dim = mesh(&layers[1]);
        assert!(dim
            .vertices
            .iter()
            .all(|v| v.color == Color32::from_black_alpha(128)));
        // The card color goes on top.
        assert_eq!(mesh(&layers[2]).texture_id, TextureId::default());
    }

    #[test]
    fn solid_cards_skip_the_picture() {
        let layers = shapes(RECT, RADIUS, 0.0, &style(255), Some(&frost(1.0, 0.5)));
        assert_eq!(
            layers.len(),
            1,
            "nothing shows through, so nothing is drawn"
        );
        assert_eq!(mesh(&layers[0]).texture_id, TextureId::default());
    }

    #[test]
    fn the_frost_fades_with_the_page_picture() {
        let layers = shapes(RECT, RADIUS, 0.0, &style(120), Some(&frost(0.5, 0.4)));
        assert!(mesh(&layers[0])
            .vertices
            .iter()
            .all(|v| v.color == Color32::from_white_alpha(128)));
        // 0.4 dimming at half visibility.
        assert!(mesh(&layers[1])
            .vertices
            .iter()
            .all(|v| v.color == Color32::from_black_alpha(51)));
        // No dimming, no dimming layer.
        assert_eq!(
            shapes(RECT, RADIUS, 0.0, &style(120), Some(&frost(1.0, 0.0))).len(),
            2
        );
    }

    #[test]
    fn every_layer_stays_inside_the_rounded_card() {
        for layer in shapes(RECT, RADIUS, 0.0, &style(120), Some(&frost(1.0, 0.5))) {
            for vertex in &mesh(&layer).vertices {
                assert!(RECT.expand(0.01).contains(vertex.pos));
            }
        }
        // The corners are cut: no vertex sits in the very corner.
        let layers = shapes(RECT, RADIUS, 0.0, &style(255), None);
        let corner_distance = mesh(&layers[0])
            .vertices
            .iter()
            .map(|v| v.pos.distance(RECT.left_top()))
            .fold(f32::MAX, f32::min);
        assert!(corner_distance > 1.0, "the corner is rounded off");
    }

    #[test]
    fn card_edges_are_soft_when_asked() {
        let layers = shapes(RECT, RADIUS, 1.0, &style(255), None);
        let card = mesh(&layers[0]);
        assert!(card.vertices.iter().any(|v| v.color.a() == 0), "a fringe");
        assert!(
            card.vertices.iter().any(|v| v.color.a() == 255),
            "a solid part"
        );
        // The solid part is inside the card, the fringe straddles its edge.
        for vertex in &card.vertices {
            assert!(RECT.expand(0.51).contains(vertex.pos), "{:?}", vertex.pos);
            if vertex.color.a() == 255 {
                assert!(RECT.contains(vertex.pos), "{:?}", vertex.pos);
            }
        }
        // The same goes for the picture layer of a frosted card, and the fringe
        // keeps looking at the right part of the picture.
        let layers = shapes(RECT, RADIUS, 1.0, &style(120), Some(&frost(1.0, 0.0)));
        let picture = mesh(&layers[0]);
        assert!(picture.vertices.iter().any(|v| v.color.a() == 0));
        assert!(picture
            .vertices
            .iter()
            .all(|v| v.uv.x.is_finite() && v.uv.y.is_finite()));
    }

    #[test]
    fn empty_rects_draw_nothing() {
        let empty = Rect::from_min_size(pos2(5.0, 5.0), vec2(0.0, 30.0));
        assert!(shapes(empty, RADIUS, 0.0, &style(255), None).is_empty());
    }
}
