//! Toolbar icons drawn as vector strokes, matching the brand symbol's single-stroke style.
//!
//! Each icon is designed in a 16×16 box centered on the origin and scaled to
//! `METRICS.icon_size`, so no icon font is needed.

use std::f32::consts::PI;

use egui::{Color32, Mesh, Painter, Pos2, Response, Sense, Shape, Stroke, Vec2, vec2};
use vb_theme::METRICS;

use super::style::{self, LINE_WIDTH, color};

/// Side of the design box every icon is drawn in.
const DESIGN_SIZE: f32 = 16.0;

/// A toolbar icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Icon {
    Back,
    Forward,
    Reload,
    NewTab,
    Close,
    Shield,
    /// Two overlapping windows: pop-ups.
    Popup,
    /// A speaker with sound waves: the tab plays sound.
    Speaker,
    /// A five-pointed star: bookmarks.
    Star,
    /// A magnifying glass: search.
    Search,
    /// A clock face: a page from the history.
    Clock,
    /// An arrow pointing up: the previous match.
    Up,
    /// An arrow pointing down: the next match.
    Down,
    /// An exclamation triangle: unencrypted HTTP page.
    Warning,
    /// A pushpin: pinned tab.
    Pin,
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
        Icon::NewTab => plus(),
        Icon::Close => cross(),
        Icon::Shield => shield(),
        Icon::Popup => popup(),
        Icon::Speaker => speaker(),
        Icon::Star => vec![star()],
        Icon::Search => search(),
        Icon::Clock => clock(),
        Icon::Up => turned(arrow(-1.0)),
        Icon::Down => turned(arrow(1.0)),
        Icon::Warning => warning(),
        Icon::Pin => pin(),
    };
    design
        .into_iter()
        .map(|line| line.into_iter().map(place).collect())
        .collect()
}

/// Paints a solid star centered on `center`, `size` logical pixels wide,
/// under the outline [`Icon::Star`] draws.
pub(super) fn fill_star(painter: &Painter, center: Pos2, size: f32, fill: Color32) {
    let scale = size / DESIGN_SIZE;
    let outline = star();
    // The star is star-shaped around its center, so a fan of triangles from
    // the center covers it exactly.
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, fill);
    for point in &outline {
        mesh.colored_vertex(center + *point * scale, fill);
    }
    let corners = outline.len() as u32;
    for index in 1..corners {
        mesh.add_triangle(0, index, index + 1);
    }
    painter.add(Shape::mesh(mesh));
}

/// The closed outline of a five-pointed star, point up.
fn star() -> Vec<Vec2> {
    const OUTER: f32 = 7.0;
    const INNER: f32 = 2.9;
    // A star's center sits a little below the middle of its height.
    let center = vec2(0.0, 0.6);
    (0..=10_u8)
        .map(|corner| {
            let radius = if corner % 2 == 0 { OUTER } else { INNER };
            let angle = -PI / 2.0 + f32::from(corner) * PI / 5.0;
            center + Vec2::angled(angle) * radius
        })
        .collect()
}

/// A circle of `radius` around `center`, as a closed polyline.
fn circle(center: Vec2, radius: f32) -> Vec<Vec2> {
    const STEPS: u8 = 24;
    (0..=STEPS)
        .map(|step| center + Vec2::angled(2.0 * PI * f32::from(step) / f32::from(STEPS)) * radius)
        .collect()
}

/// A lens with a handle towards the lower right.
fn search() -> Vec<Vec<Vec2>> {
    let lens = vec2(-1.5, -1.5);
    let radius = 4.5;
    let rim = lens + Vec2::angled(PI / 4.0) * radius;
    vec![circle(lens, radius), vec![rim, vec2(6.0, 6.0)]]
}

/// A clock face showing three o'clock.
fn clock() -> Vec<Vec<Vec2>> {
    vec![
        circle(Vec2::ZERO, 6.0),
        vec![vec2(0.0, -3.5), Vec2::ZERO, vec2(3.0, 0.0)],
    ]
}

/// A horizontal arrow; `direction` is -1.0 for left and 1.0 for right.
fn arrow(direction: f32) -> Vec<Vec<Vec2>> {
    let tip = vec2(6.0 * direction, 0.0);
    let shaft = vec![vec2(-6.0 * direction, 0.0), tip];
    let head = vec![vec2(1.0 * direction, -5.0), tip, vec2(1.0 * direction, 5.0)];
    vec![shaft, head]
}

/// `lines` turned a quarter, so a horizontal arrow points up or down.
fn turned(lines: Vec<Vec<Vec2>>) -> Vec<Vec<Vec2>> {
    lines
        .into_iter()
        .map(|line| {
            line.into_iter()
                .map(|point| vec2(point.y, point.x))
                .collect()
        })
        .collect()
}

/// A plus sign.
fn plus() -> Vec<Vec<Vec2>> {
    vec![
        vec![vec2(-6.0, 0.0), vec2(6.0, 0.0)],
        vec![vec2(0.0, -6.0), vec2(0.0, 6.0)],
    ]
}

/// An "×".
fn cross() -> Vec<Vec<Vec2>> {
    vec![
        vec![vec2(-5.0, -5.0), vec2(5.0, 5.0)],
        vec![vec2(-5.0, 5.0), vec2(5.0, -5.0)],
    ]
}

/// A speaker cone facing right, with two sound waves.
fn speaker() -> Vec<Vec<Vec2>> {
    let wave = |radius: f32| {
        (-3..=3)
            .map(|step| Vec2::angled(f32::from(step as i8) * 0.22) * radius + vec2(0.5, 0.0))
            .collect()
    };
    vec![
        vec![
            vec2(-6.5, -2.0),
            vec2(-4.0, -2.0),
            vec2(-0.5, -5.5),
            vec2(-0.5, 5.5),
            vec2(-4.0, 2.0),
            vec2(-6.5, 2.0),
            vec2(-6.5, -2.0),
        ],
        wave(2.5),
        wave(5.5),
    ]
}

/// A window in front of another, offset up and to the right.
fn popup() -> Vec<Vec<Vec2>> {
    vec![
        vec![
            vec2(-6.0, -2.5),
            vec2(2.5, -2.5),
            vec2(2.5, 6.0),
            vec2(-6.0, 6.0),
            vec2(-6.0, -2.5),
        ],
        vec![vec2(-6.0, 0.5), vec2(2.5, 0.5)],
        vec![
            vec2(-2.5, -2.5),
            vec2(-2.5, -6.0),
            vec2(6.0, -6.0),
            vec2(6.0, 2.5),
            vec2(2.5, 2.5),
        ],
    ]
}

/// A closed shield outline, pointed at the bottom.
fn shield() -> Vec<Vec<Vec2>> {
    vec![vec![
        vec2(0.0, -6.5),
        vec2(5.5, -4.5),
        vec2(5.5, 0.0),
        vec2(4.0, 3.5),
        vec2(0.0, 6.5),
        vec2(-4.0, 3.5),
        vec2(-5.5, 0.0),
        vec2(-5.5, -4.5),
        vec2(0.0, -6.5),
    ]]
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
fn disabled(color: Color32) -> Color32 {
    color.gamma_multiply(0.5)
}

/// Size of a round icon button and of the icon inside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ButtonSize {
    pub(super) side: f32,
    pub(super) icon: f32,
}

impl ButtonSize {
    /// Toolbar buttons.
    pub(super) const REGULAR: Self = Self {
        side: METRICS.control_height,
        icon: METRICS.icon_size,
    };
    /// Close buttons inside tabs.
    pub(super) const SMALL: Self = Self {
        side: METRICS.small_button_size,
        icon: METRICS.small_icon_size,
    };
}

/// A round icon button: chip background on hover, accent ring when focused by
/// keyboard, faded icon when disabled. The tooltip shows in every state.
pub(super) fn button(
    ui: &mut egui::Ui,
    icon: Icon,
    enabled: bool,
    label: &str,
    size: ButtonSize,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(size.side, size.side), sense);
    let palette = style::palette(ui.ctx());
    let painter = ui.painter();
    let center = rect.center();
    let radius = size.side / 2.0;

    if enabled && response.is_pointer_button_down_on() {
        painter.circle_filled(center, radius, color(palette.border));
    } else if enabled && response.hovered() {
        painter.circle_filled(center, radius, color(palette.chip));
    }
    if response.has_focus() {
        let ring = Stroke::new(LINE_WIDTH, color(palette.accent));
        painter.circle_stroke(center, radius - LINE_WIDTH, ring);
    }

    let ink = if enabled {
        color(palette.text)
    } else {
        disabled(color(palette.text_muted))
    };
    paint(
        painter,
        icon,
        center,
        size.icon,
        Stroke::new(METRICS.icon_stroke, ink),
    );
    response.on_hover_text(label)
}

/// Exclamation mark inside a triangle, for unencrypted HTTP pages.
fn warning() -> Vec<Vec<Vec2>> {
    vec![
        vec![
            vec2(0.0, -6.0),
            vec2(6.5, 5.5),
            vec2(-6.5, 5.5),
            vec2(0.0, -6.0),
        ],
        vec![vec2(0.0, -2.0), vec2(0.0, 1.5)],
        vec![vec2(0.0, 3.2), vec2(0.0, 3.8)],
    ]
}

/// A compact pushpin, for pinned tabs.
fn pin() -> Vec<Vec<Vec2>> {
    vec![
        vec![vec2(-3.5, -5.5), vec2(3.5, -5.5)],
        vec![
            vec2(-2.2, -5.5),
            vec2(-2.2, -1.0),
            vec2(-4.5, 1.5),
            vec2(4.5, 1.5),
            vec2(2.2, -1.0),
            vec2(2.2, -5.5),
        ],
        vec![vec2(0.0, 1.5), vec2(0.0, 6.0)],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Icon; 15] = [
        Icon::Back,
        Icon::Forward,
        Icon::Reload,
        Icon::NewTab,
        Icon::Close,
        Icon::Shield,
        Icon::Popup,
        Icon::Speaker,
        Icon::Star,
        Icon::Search,
        Icon::Clock,
        Icon::Up,
        Icon::Down,
        Icon::Warning,
        Icon::Pin,
    ];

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
    fn star_outline_is_closed_with_five_points() {
        let outline = star();
        assert_eq!(outline.len(), 11);
        assert!((outline[0] - outline[10]).length() < 1e-4);
        let tips = outline[..10]
            .iter()
            .step_by(2)
            .filter(|point| point.y < 0.0)
            .count();
        assert_eq!(tips, 3, "the top point and the two arms");
    }

    #[test]
    fn shield_outline_is_closed() {
        let lines = polylines(Icon::Shield, Pos2::ZERO, 16.0);
        let outline = &lines[0];
        assert_eq!(outline.first(), outline.last());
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
    fn up_and_down_point_the_right_way() {
        let tip = |icon| polylines(icon, Pos2::ZERO, 16.0)[0][1];
        assert!(tip(Icon::Up).y < 0.0, "screen y grows downwards");
        assert!(tip(Icon::Down).y > 0.0);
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
