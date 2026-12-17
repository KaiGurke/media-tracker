//! Smooth edges for meshes.
//!
//! egui softens the edges of the shapes it fills with one color and of lines,
//! but not of meshes, and the gradient buttons, the gloss and the card
//! backgrounds are meshes. Their edges come out jagged. The fix is the one egui
//! itself uses: a one pixel wide fringe around the shape that fades from the
//! shape's color to nothing.

use eframe::egui::epaint::{Mesh, Vertex};
use eframe::egui::{Color32, Pos2, Vec2};

/// How close two points have to be to count as the same.
const SAME_POINT: f32 = 1e-3;

/// `points` without points that repeat the one before (or the first one at the
/// end). A rounded rectangle with square corners has several points at every
/// corner, which would make the direction of its edges there undefined.
pub fn without_repeats(points: &[Pos2]) -> Vec<Pos2> {
    let mut kept: Vec<Pos2> = Vec::with_capacity(points.len());
    for point in points {
        if kept
            .last()
            .is_none_or(|last| last.distance(*point) > SAME_POINT)
        {
            kept.push(*point);
        }
    }
    while kept.len() > 1 && kept[0].distance(kept[kept.len() - 1]) <= SAME_POINT {
        kept.pop();
    }
    kept
}

/// For every point of the convex `points` (no repeats), the vector to move it
/// by so that the polygon's edges move outwards by one unit.
fn outward(points: &[Pos2]) -> Vec<Vec2> {
    let count = points.len();
    let area: f32 = (0..count)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % count]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    // The outside of an edge, for the direction the outline runs in.
    let side = if area >= 0.0 { 1.0 } else { -1.0 };
    let normal = |from: Pos2, to: Pos2| {
        let direction = (to - from).normalized();
        Vec2::new(direction.y, -direction.x) * side
    };
    (0..count)
        .map(|i| {
            let before = normal(points[(i + count - 1) % count], points[i]);
            let after = normal(points[i], points[(i + 1) % count]);
            let sum = before + after;
            let length_sq = sum.length_sq();
            if length_sq < 1e-6 {
                return before;
            }
            // The miter: moves both edges by exactly one unit. Sharp corners
            // are limited so they do not grow spikes.
            let miter = sum * (2.0 / length_sq);
            if miter.length() > 3.0 {
                miter.normalized() * 3.0
            } else {
                miter
            }
        })
        .collect()
}

/// Adds the convex polygon `points` to `mesh` as a fan of triangles around its
/// middle. `vertex` gives the texture coordinate and color of any position; a
/// mesh without a picture uses egui's white pixel for the coordinate.
///
/// With a `feather` above zero the edge is soft: the polygon is drawn half of
/// `feather` smaller and a fringe of that width, fading out, goes around it.
/// Pass `1 / pixels_per_point` to get a one pixel fringe.
pub fn feathered_fan(
    mesh: &mut Mesh,
    points: &[Pos2],
    feather: f32,
    vertex: impl Fn(Pos2) -> (Pos2, Color32),
) {
    let points = without_repeats(points);
    if points.len() < 3 {
        return;
    }
    let count = points.len() as u32;
    let first = mesh.vertices.len() as u32;
    let push = |mesh: &mut Mesh, pos: Pos2, uv: Pos2, color: Color32| {
        mesh.vertices.push(Vertex { pos, uv, color });
    };

    let middle = points.iter().fold(Pos2::ZERO, |sum, p| sum + p.to_vec2()) / points.len() as f32;
    let (uv, color) = vertex(middle);
    push(mesh, middle, uv, color);

    let moves = (feather > 0.0).then(|| outward(&points));
    let shift = |i: usize, amount: f32| match &moves {
        Some(moves) => points[i] + moves[i] * amount,
        None => points[i],
    };
    for i in 0..points.len() {
        let pos = shift(i, -feather / 2.0);
        let (uv, color) = vertex(pos);
        push(mesh, pos, uv, color);
    }
    for i in 0..count {
        mesh.add_triangle(first, first + 1 + i, first + 1 + (i + 1) % count);
    }

    if moves.is_some() {
        let outer = first + 1 + count;
        for i in 0..points.len() {
            let pos = shift(i, feather / 2.0);
            let (uv, _) = vertex(pos);
            push(mesh, pos, uv, Color32::TRANSPARENT);
        }
        for i in 0..count {
            let next = (i + 1) % count;
            let (inner_a, inner_b) = (first + 1 + i, first + 1 + next);
            let (outer_a, outer_b) = (outer + i, outer + next);
            mesh.add_triangle(inner_a, inner_b, outer_b);
            mesh.add_triangle(inner_a, outer_b, outer_a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::epaint::WHITE_UV;
    use eframe::egui::{pos2, Rect};

    fn square() -> Vec<Pos2> {
        vec![
            pos2(0.0, 0.0),
            pos2(10.0, 0.0),
            pos2(10.0, 10.0),
            pos2(0.0, 10.0),
        ]
    }

    fn flat(mesh: &mut Mesh, points: &[Pos2], feather: f32) {
        feathered_fan(mesh, points, feather, |_| (WHITE_UV, Color32::RED));
    }

    #[test]
    fn without_a_feather_it_is_a_plain_fan() {
        let mut mesh = Mesh::default();
        flat(&mut mesh, &square(), 0.0);
        assert_eq!(mesh.vertices.len(), 1 + 4);
        assert_eq!(mesh.indices.len(), 4 * 3);
        assert!(mesh.vertices.iter().all(|v| v.color == Color32::RED));
    }

    #[test]
    fn a_feather_adds_a_fringe_that_fades_out() {
        let mut mesh = Mesh::default();
        flat(&mut mesh, &square(), 1.0);
        // The middle, the shrunk shape and the fringe.
        assert_eq!(mesh.vertices.len(), 1 + 4 + 4);
        let solid: Vec<_> = mesh.vertices[..5].iter().collect();
        let fringe: Vec<_> = mesh.vertices[5..].iter().collect();
        assert!(solid.iter().all(|v| v.color == Color32::RED));
        assert!(fringe.iter().all(|v| v.color == Color32::TRANSPARENT));

        // The solid part is half a unit smaller, the fringe half a unit bigger:
        // together they straddle the original edge.
        let bounds = |vertices: &[&Vertex]| {
            Rect::from_points(&vertices.iter().map(|v| v.pos).collect::<Vec<_>>())
        };
        assert_eq!(
            bounds(&solid),
            Rect::from_min_max(pos2(0.5, 0.5), pos2(9.5, 9.5))
        );
        assert_eq!(
            bounds(&fringe),
            Rect::from_min_max(pos2(-0.5, -0.5), pos2(10.5, 10.5))
        );
    }

    #[test]
    fn the_fringe_is_the_same_width_all_around_whatever_way_the_outline_runs() {
        for reversed in [false, true] {
            let mut points = square();
            if reversed {
                points.reverse();
            }
            let mut mesh = Mesh::default();
            flat(&mut mesh, &points, 2.0);
            let bounds =
                Rect::from_points(&mesh.vertices[5..].iter().map(|v| v.pos).collect::<Vec<_>>());
            assert_eq!(
                bounds,
                Rect::from_min_max(pos2(-1.0, -1.0), pos2(11.0, 11.0)),
                "reversed: {reversed}"
            );
        }
    }

    #[test]
    fn repeated_points_do_not_break_the_corners() {
        // Square corners made of several identical points, as a rounded
        // rectangle with radius 0 has.
        let mut points = Vec::new();
        for corner in square() {
            points.extend([corner; 4]);
        }
        assert_eq!(without_repeats(&points), square());
        let mut mesh = Mesh::default();
        flat(&mut mesh, &points, 1.0);
        assert_eq!(mesh.vertices.len(), 1 + 4 + 4, "the repeats are gone");
        assert!(mesh
            .vertices
            .iter()
            .all(|v| v.pos.x.is_finite() && v.pos.y.is_finite()));
        // The corners stay square: the fringe grows by the same amount
        // sideways as upwards.
        let top_left = mesh.vertices[5].pos;
        assert_eq!(top_left, pos2(-0.5, -0.5));
    }

    #[test]
    fn no_triangle_is_degenerate_and_together_they_cover_the_fringe() {
        let mut mesh = Mesh::default();
        flat(&mut mesh, &square(), 1.0);
        let areas: Vec<f32> = mesh
            .indices
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize].pos);
                ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs() / 2.0
            })
            .collect();
        assert!(areas.iter().all(|a| *a > 1e-3));
        // The solid 9 by 9 square plus the 1 wide ring around it: 11 by 11
        // minus 9 by 9 is 40, and the fringe's own middle is the solid square.
        let total: f32 = areas.iter().sum();
        assert!((total - 121.0).abs() < 0.01, "{total}");
    }

    #[test]
    fn a_picture_keeps_its_coordinates_on_the_fringe() {
        let mut mesh = Mesh::default();
        feathered_fan(&mut mesh, &square(), 1.0, |pos| {
            (pos2(pos.x / 10.0, pos.y / 10.0), Color32::WHITE)
        });
        for vertex in &mesh.vertices {
            assert!((vertex.uv.x - vertex.pos.x / 10.0).abs() < 1e-5);
        }
    }

    #[test]
    fn sharp_corners_do_not_grow_spikes() {
        // A very thin triangle: the miter would be huge.
        let sliver = vec![pos2(0.0, 0.0), pos2(100.0, 0.0), pos2(100.0, 1.0)];
        let mut mesh = Mesh::default();
        flat(&mut mesh, &sliver, 2.0);
        for (outer, original) in mesh.vertices[4..].iter().zip(&sliver) {
            assert!(outer.pos.distance(*original) <= 3.5, "{outer:?}");
        }
    }
}
