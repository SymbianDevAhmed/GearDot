//! Window chrome, workspace background and navigation painting.
use super::*;

pub(super) fn paint_glass_edge(painter: &egui::Painter, bounds: Rect, light: bool) {
    let highlight = |alpha| Color32::from_white_alpha(alpha);
    painter.rect_stroke(
        bounds,
        WINDOW_RADIUS,
        Stroke::new(1.0_f32, highlight(if light { 145 } else { 88 })),
        egui::StrokeKind::Inside,
    );
    painter.rect_stroke(
        bounds.shrink(1.2),
        WINDOW_RADIUS - 1.2,
        Stroke::new(2.0_f32, highlight(25)),
        egui::StrokeKind::Inside,
    );
    let y = bounds.top() + 1.8;
    let edge = |fraction| Pos2::new(egui::lerp(bounds.x_range(), fraction), y);
    painter.line_segment(
        [edge(0.075), edge(0.36)],
        Stroke::new(1.0_f32, highlight(105)),
    );
    painter.line_segment(
        [edge(0.36), edge(0.55)],
        Stroke::new(1.0_f32, highlight(45)),
    );
}

pub(super) fn rounded_outline(rect: Rect, radius: f32) -> impl Iterator<Item = Pos2> {
    let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let centers = [
        rect.right_top() + Vec2::new(-radius, radius),
        rect.right_bottom() - Vec2::splat(radius),
        rect.left_bottom() + Vec2::new(radius, -radius),
        rect.left_top() + Vec2::splat(radius),
    ];
    centers
        .into_iter()
        .enumerate()
        .flat_map(move |(corner, center)| {
            (0..=CORNER_STEPS).map(move |step| {
                let angle = (corner as f32 - 1.0 + step as f32 / CORNER_STEPS as f32)
                    * std::f32::consts::FRAC_PI_2;
                center + Vec2::new(angle.cos(), angle.sin()) * radius
            })
        })
}

pub(super) fn paint_window_chrome(
    painter: &egui::Painter,
    window: Rect,
    workspace: Rect,
    fill: Color32,
) {
    let feather = 1.0 / painter.ctx().pixels_per_point();
    let inner_edge = rounded_outline(window.shrink(feather), WINDOW_RADIUS - feather);
    let outer_edge = rounded_outline(window, WINDOW_RADIUS);
    let workspace_edge = rounded_outline(workspace, WORKSPACE_RADIUS);
    let mut mesh = egui::Mesh::default();
    for ((outer, inner), workspace) in outer_edge.zip(inner_edge).zip(workspace_edge) {
        mesh.colored_vertex(outer, Color32::TRANSPARENT);
        mesh.colored_vertex(inner, fill);
        mesh.colored_vertex(workspace, fill);
    }
    let vertex_count = mesh.vertices.len() as u32;
    for i in (0..vertex_count).step_by(3) {
        let next = (i + 3) % vertex_count;
        mesh.add_triangle(i, next, next + 1);
        mesh.add_triangle(i, next + 1, i + 1);
        mesh.add_triangle(i + 1, next + 1, next + 2);
        mesh.add_triangle(i + 1, next + 2, i + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
}

pub(super) fn paint_workspace(
    painter: &egui::Painter,
    rect: Rect,
    top: Color32,
    bottom: Color32,
    image: Option<&egui::TextureHandle>,
) {
    if !rect.is_positive() {
        return;
    }
    let tint = |position: Pos2| {
        top.lerp_to_gamma(
            bottom,
            ((position.y - rect.top()) / rect.height()).clamp(0.0, 1.0),
        )
    };
    let mut mesh = image.map_or_else(egui::Mesh::default, |image| {
        egui::Mesh::with_texture(image.id())
    });
    let crop = image.map(|image| {
        let size = image.size_vec2();
        let scale = (rect.width() / size.x).max(rect.height() / size.y);
        rect.size() / (size * scale)
    });
    let vertex = |mesh: &mut egui::Mesh, position: Pos2| {
        if let Some(crop) = crop {
            let relative = (position - rect.center()) / rect.size();
            let uv = Pos2::new(0.5 + relative.x * crop.x, 0.5 + relative.y * crop.y);
            mesh.vertices.push(egui::epaint::Vertex {
                pos: position,
                uv,
                color: tint(position),
            });
        } else {
            mesh.colored_vertex(position, tint(position));
        }
    };
    vertex(&mut mesh, rect.center());
    for position in rounded_outline(rect, WORKSPACE_RADIUS) {
        vertex(&mut mesh, position);
    }
    let last = (mesh.vertices.len() - 1) as u32;
    for index in 1..last {
        mesh.add_triangle(0, index, index + 1);
    }
    mesh.add_triangle(0, last, 1);
    painter.add(egui::Shape::mesh(mesh));
}

pub(super) fn navigation_item(
    ui: &mut egui::Ui,
    palette: &Palette,
    page: Page,
    label: &str,
    selected: bool,
) -> bool {
    let (response, painter) =
        ui.allocate_painter(Vec2::new(ui.available_width(), 48.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label)
    });
    let bounds = response.rect;
    if selected || response.hovered() || response.has_focus() {
        painter.rect_filled(bounds, 7, colour(palette.selection));
    }
    let ink = colour(if selected {
        palette.accent
    } else {
        palette.text
    });
    let center = Pos2::new(bounds.center().x, bounds.top() + 16.0);
    let p = |x, y| center + Vec2::new(x, y);
    let stroke = Stroke::new(1.3_f32, ink);
    match page {
        Page::Overview => {
            painter.rect_stroke(
                Rect::from_min_max(p(-8.0, -6.0), p(4.0, 3.5)),
                2,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(-6.0, 6.0), p(-2.0, 6.0)], stroke);
            let phone = Rect::from_min_max(p(1.0, -2.0), p(8.0, 7.0));
            painter.rect_filled(
                phone.expand(0.6),
                2,
                colour(if selected || response.hovered() || response.has_focus() {
                    palette.selection
                } else {
                    palette.background
                }),
            );
            painter.rect_stroke(phone, 2, stroke, egui::StrokeKind::Inside);
            painter.circle_filled(p(4.5, 4.9), 0.7, ink);
        }
        Page::Earbuds => {
            device_glyph(
                &painter,
                center,
                DeviceGlyph::Earbuds,
                ink,
                colour(palette.background),
            );
        }
        Page::QuickControls => {
            painter.add(egui::Shape::line(
                vec![
                    p(1.0, -7.0),
                    p(-5.0, 1.0),
                    p(0.0, 1.0),
                    p(-1.0, 7.0),
                    p(5.0, -1.0),
                    p(0.0, -1.0),
                    p(1.0, -7.0),
                ],
                stroke,
            ));
        }
        Page::Diagnostics => {
            painter.circle_stroke(p(-1.5, -1.5), 4.5, stroke);
            painter.line_segment([p(2.0, 2.0), p(6.0, 6.0)], stroke);
        }
        Page::Backup => {
            painter.rect_stroke(
                Rect::from_min_max(p(-6.4, -3.6), p(6.4, 6.0)),
                1.4,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(-7.2, -6.6), p(7.2, -3.6)),
                1.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(-2.0, 0.0), p(2.0, 0.0)], stroke);
        }
        Page::Settings => {
            for (y, x) in [(-4.5, -2.5), (0.0, 2.0), (4.5, -1.0)] {
                painter.line_segment([p(-7.0, y), p(7.0, y)], stroke);
                painter.circle_filled(p(x, y), 2.1, ink);
            }
        }
        Page::Updates => {
            // A circular arrow: refresh, check for a newer version.
            let points: Vec<Pos2> = (0..=20)
                .map(|step| {
                    let angle = -2.2 + 4.6 * step as f32 / 20.0;
                    center + Vec2::new(angle.cos(), angle.sin()) * 6.5
                })
                .collect();
            let tip = *points.last().unwrap_or(&center);
            painter.add(egui::Shape::line(points, stroke));
            painter.line_segment([tip, tip + Vec2::new(-3.6, 0.4)], stroke);
            painter.line_segment([tip, tip + Vec2::new(0.6, -3.6)], stroke);
        }
        Page::About => {
            painter.circle_stroke(center, 7.0, stroke);
            painter.circle_filled(p(0.0, -3.0), 0.9, ink);
            painter.line_segment([p(0.0, 0.0), p(0.0, 3.5)], stroke);
        }
    }
    let label_bounds = bounds.shrink2(Vec2::new(5.0, 0.0));
    let font = egui::FontId::new(
        CAPTION_SIZE,
        if selected {
            heading_family()
        } else {
            egui::FontFamily::Proportional
        },
    );
    let mut text = painter.layout_no_wrap(label.to_owned(), font.clone(), ink);
    if text.size().x > label_bounds.width() {
        let scale = label_bounds.width() / text.size().x;
        text = painter.layout_no_wrap(
            label.to_owned(),
            egui::FontId::new(font.size * scale, font.family.clone()),
            ink,
        );
    }
    let label_center = Pos2::new(bounds.center().x, bounds.top() + 34.0);
    painter
        .with_clip_rect(label_bounds)
        .galley(label_center - text.size() / 2.0, text, ink);
    response.clicked()
}
