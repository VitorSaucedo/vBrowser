//! Toolbar icons drawn as vector strokes, matching the brand symbol's single-stroke style.
//!
//! Each icon is designed in a 16×16 box centered on the origin and scaled to
//! `METRICS.icon_size`, so no icon font is needed.

use std::f32::consts::PI;

use egui::{Color32, Painter, Pos2, Stroke, Vec2, vec2};

/// Side of the design box every icon is drawn in.
const DESIGN_SIZE: f32 = 16.0;

/// A toolbar icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Icon {
    Back,
    Forward,
    Reload,
}

/// Paints `icon` centered on `center`, `size` logical pixels wide.
pub(super) fn paint(painter: &Painter, icon: Icon, center: Pos2, size: f32, stroke: Stroke) {
    for line in polylines(icon, center, size) {
        painter.line(line, stroke);
    }
}

/// The strokes that make up `icon`, as open polylines.
fn polylines(icon: Icon, center: Pos2, size: f32) -> Vec<Vec<Pos2>> {
    let scale = size / DESIGN_SIZE;
    let place = |point: Vec2| center + point * scale;
    let design = match icon {
        Icon::Back => arrow(-1.0),
        Icon::Forward => arrow(1.0),
        Icon::Reload => reload(),
    };
    design
        .into_iter()
        .map(|line| line.into_iter().map(place).collect())
        .collect()
}

/// A horizontal arrow; `direction` is -1.0 for left and 1.0 for right.
fn arrow(direction: f32) -> Vec<Vec<Vec2>> {
    let tip = vec2(6.0 * direction, 0.0);
    let shaft = vec![vec2(-6.0 * direction, 0.0), tip];
    let head = vec![vec2(1.0 * direction, -5.0), tip, vec2(1.0 * direction, 5.0)];
    vec![shaft, head]
}

/// A clockwise arc with an arrowhead at its upper-right end.
fn reload() -> Vec<Vec<Vec2>> {
    const RADIUS: f32 = 5.5;
    const STEPS: u16 = 24;
    const HEAD_LENGTH: f32 = 3.5;
    // Screen y grows downwards, so increasing angles run clockwise.
    let start = 40.0_f32.to_radians();
    let end = 320.0_f32.to_radians();

    let arc = (0..=STEPS)
        .map(|step| {
            let angle = start + (end - start) * f32::from(step) / f32::from(STEPS);
            Vec2::angled(angle) * RADIUS
        })
        .collect();

    let tip = Vec2::angled(end) * RADIUS;
    // Direction of travel at the end of the arc (the tangent).
    let travel = Vec2::angled(end + PI / 2.0);
    let wing = |turn: f32| tip - rotate(travel, turn) * HEAD_LENGTH;
    let head = vec![wing(0.7), tip, wing(-0.7)];
    vec![arc, head]
}

fn rotate(vector: Vec2, angle: f32) -> Vec2 {
    let (sin, cos) = angle.sin_cos();
    vec2(
        vector.x * cos - vector.y * sin,
        vector.x * sin + vector.y * cos,
    )
}

/// Faded color for icons of disabled buttons (exempt from WCAG contrast).
pub(super) fn disabled(color: Color32) -> Color32 {
    color.gamma_multiply(0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Icon; 3] = [Icon::Back, Icon::Forward, Icon::Reload];

    #[test]
    fn icons_stay_inside_their_box() {
        let center = Pos2::new(100.0, 50.0);
        for icon in ALL {
            for point in polylines(icon, center, 16.0).concat() {
                let offset = point - center;
                assert!(
                    offset.x.abs() <= 8.0 && offset.y.abs() <= 8.0,
                    "{icon:?}: {point:?}"
                );
            }
        }
    }

    #[test]
    fn icons_scale_with_size() {
        let center = Pos2::ZERO;
        let small = polylines(Icon::Reload, center, 16.0).concat();
        let large = polylines(Icon::Reload, center, 32.0).concat();
        for (small, large) in small.iter().zip(&large) {
            assert!((large.to_vec2() - small.to_vec2() * 2.0).length() < 1e-4);
        }
    }

    #[test]
    fn forward_mirrors_back() {
        let back = polylines(Icon::Back, Pos2::ZERO, 16.0).concat();
        let forward = polylines(Icon::Forward, Pos2::ZERO, 16.0).concat();
        assert_eq!(back.len(), forward.len());
        for (back, forward) in back.iter().zip(&forward) {
            assert_eq!((back.x, back.y), (-forward.x, forward.y));
        }
    }

    #[test]
    fn reload_arrowhead_sits_on_the_arc_end() {
        let lines = polylines(Icon::Reload, Pos2::ZERO, 16.0);
        let arc_end = *lines[0].last().unwrap();
        let tip = lines[1][1];
        assert!((arc_end - tip).length() < 1e-4);
        assert!((tip.to_vec2().length() - 5.5).abs() < 1e-4);
    }

    #[test]
    fn every_icon_has_strokes() {
        for icon in ALL {
            let lines = polylines(icon, Pos2::ZERO, 16.0);
            assert!(!lines.is_empty() && lines.iter().all(|line| line.len() >= 2));
        }
    }
}
