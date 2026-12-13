//! 24x24 Lucide-style outline vector icons (2px stroke) and VietCalendar brand logo
//! drawn with `egui::Painter` per VietSoft Design System (`api/assets/Icons.md`, `Apps/VietCalendar.svg`).

use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, pos2, vec2};

use crate::theme::ds;

#[derive(Debug, Clone, Copy)]
pub enum Icon {
    Menu,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    ChevronUp,
    Plus,
    Search,
    Moon,
    Bell,
    Help,
    Settings,
    People,
    Check,
    Sun,
    Edit,
    Trash,
    Close,
    Clock,
    Location,
    Repeat,
    AlignLeft,
    Globe,
    Lock,
}

/// Paint the official VietSoft `VietCalendar.svg` app mark inside `rect` (64×64 viewBox).
/// Fixed brand colors (#7440B5 purple, #FFFFFF page, #E5C5FF rings) do not invert in dark mode.
pub fn paint_vietcalendar_logo(painter: &egui::Painter, rect: Rect) {
    let s = rect.width().min(rect.height()) / 64.0;
    let o = rect.center() - vec2(32.0 * s, 32.0 * s);
    let p = |x: f32, y: f32| -> Pos2 { pos2(o.x + x * s, o.y + y * s) };
    let r = |x: f32, y: f32, w: f32, h: f32| -> Rect {
        Rect::from_min_size(p(x, y), vec2(w * s, h * s))
    };

    let purple = Color32::from_rgb(0x74, 0x40, 0xb5);
    let ring_lavender = Color32::from_rgb(0xe5, 0xc5, 0xff);

    // Outer rounded square (rx=14)
    let outer_r = (14.0 * s).round().clamp(2.0, 255.0) as u8;
    painter.rect_filled(r(0.0, 0.0, 64.0, 64.0), CornerRadius::same(outer_r), purple);

    // Inner white calendar page (x=10, y=14, w=44, h=39, rx=5)
    let page_r = (5.0 * s).round().clamp(1.0, 255.0) as u8;
    painter.rect_filled(
        r(10.0, 14.0, 44.0, 39.0),
        CornerRadius::same(page_r),
        Color32::WHITE,
    );

    // Header divider line (y=24)
    painter.line_segment([p(10.0, 24.0), p(54.0, 24.0)], Stroke::new(3.5 * s, purple));

    // Binding rings (x=21 and x=43, y=10..18)
    for rx in [21.0_f32, 43.0_f32] {
        let outer_ring = Rect::from_center_size(p(rx, 14.0), vec2(7.0 * s, 14.5 * s));
        let inner_ring = Rect::from_center_size(p(rx, 14.0), vec2(4.0 * s, 11.5 * s));
        painter.rect_filled(outer_ring, CornerRadius::same(255), purple);
        painter.rect_filled(inner_ring, CornerRadius::same(255), ring_lavender);
    }

    // "12" glyph matching SVG path:
    // m19 35 5-3v13 m8-10 c1-5 11-5 11 1 0 3-4 5-10 9 h11
    let glyph_stroke = Stroke::new((3.6 * s).max(1.4), purple);
    // "1"
    painter.add(egui::Shape::line(
        vec![p(19.0, 35.0), p(24.0, 32.0), p(24.0, 45.0)],
        glyph_stroke,
    ));
    // "2"
    let two_pts = vec![
        p(32.0, 35.0),
        p(33.2, 32.6),
        p(36.2, 31.6),
        p(39.6, 32.0),
        p(42.2, 33.6),
        p(43.0, 36.0),
        p(42.2, 38.4),
        p(38.8, 41.0),
        p(33.0, 45.0),
        p(44.0, 45.0),
    ];
    painter.add(egui::Shape::line(two_pts, glyph_stroke));
}

pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height()) / 24.0;
    let o = rect.center() - vec2(12.0 * s, 12.0 * s);
    let p = |x: f32, y: f32| -> Pos2 { pos2(o.x + x * s, o.y + y * s) };
    // VietSoft icon standard: 2px stroke in 24x24 viewBox
    let stroke = Stroke::new((2.0 * s).max(1.4), color);

    match icon {
        Icon::Menu => {
            for y in [7.0, 12.0, 17.0] {
                painter.line_segment([p(4.0, y), p(20.0, y)], stroke);
            }
        }
        Icon::ChevronLeft => {
            painter.line_segment([p(14.5, 6.0), p(8.5, 12.0)], stroke);
            painter.line_segment([p(8.5, 12.0), p(14.5, 18.0)], stroke);
        }
        Icon::ChevronRight => {
            painter.line_segment([p(9.5, 6.0), p(15.5, 12.0)], stroke);
            painter.line_segment([p(15.5, 12.0), p(9.5, 18.0)], stroke);
        }
        Icon::ChevronDown => {
            painter.line_segment([p(7.0, 10.0), p(12.0, 15.0)], stroke);
            painter.line_segment([p(12.0, 15.0), p(17.0, 10.0)], stroke);
        }
        Icon::ChevronUp => {
            painter.line_segment([p(7.0, 14.0), p(12.0, 9.0)], stroke);
            painter.line_segment([p(12.0, 9.0), p(17.0, 14.0)], stroke);
        }
        Icon::Plus => {
            painter.line_segment([p(12.0, 5.0), p(12.0, 19.0)], stroke);
            painter.line_segment([p(5.0, 12.0), p(19.0, 12.0)], stroke);
        }
        Icon::Search => {
            painter.circle_stroke(p(11.0, 11.0), 6.5 * s, stroke);
            painter.line_segment([p(16.0, 16.0), p(20.0, 20.0)], stroke);
        }
        Icon::Moon => {
            let pts: Vec<Pos2> = [
                (15.5, 4.5),
                (11.5, 5.0),
                (8.0, 7.5),
                (6.5, 11.5),
                (7.5, 15.5),
                (10.5, 18.5),
                (14.8, 19.3),
                (18.5, 17.5),
                (14.5, 16.8),
                (12.2, 14.2),
                (11.8, 10.5),
                (13.2, 7.2),
                (15.5, 4.5),
            ]
            .iter()
            .map(|&(x, y)| p(x, y))
            .collect();
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Bell => {
            let arch = [
                p(6.0, 17.0),
                p(6.0, 11.0),
                p(7.2, 7.2),
                p(10.0, 5.3),
                p(14.0, 5.3),
                p(16.8, 7.2),
                p(18.0, 11.0),
                p(18.0, 17.0),
            ];
            painter.add(egui::Shape::line(arch.to_vec(), stroke));
            painter.line_segment([p(4.0, 17.0), p(20.0, 17.0)], stroke);
            painter.line_segment([p(10.0, 20.0), p(14.0, 20.0)], stroke);
        }
        Icon::Help => {
            painter.circle_stroke(p(12.0, 12.0), 9.0 * s, stroke);
            let q = [
                p(9.6, 9.5),
                p(10.5, 8.0),
                p(12.3, 7.8),
                p(13.9, 8.8),
                p(13.7, 10.7),
                p(12.0, 12.1),
                p(12.0, 13.8),
            ];
            painter.add(egui::Shape::line(q.to_vec(), stroke));
            painter.circle_filled(p(12.0, 16.8), (1.2 * s).max(1.1), color);
        }
        Icon::Settings => {
            painter.circle_stroke(p(12.0, 12.0), 3.2 * s, stroke);
            for (x1, y1, x2, y2) in [
                (12.0, 3.0, 12.0, 5.8),
                (12.0, 18.2, 12.0, 21.0),
                (3.0, 12.0, 5.8, 12.0),
                (18.2, 12.0, 21.0, 12.0),
                (5.6, 5.6, 7.6, 7.6),
                (16.4, 16.4, 18.4, 18.4),
                (18.4, 5.6, 16.4, 7.6),
                (7.6, 16.4, 5.6, 18.4),
            ] {
                painter.line_segment([p(x1, y1), p(x2, y2)], stroke);
            }
        }
        Icon::People => {
            painter.circle_stroke(p(9.0, 8.0), 3.2 * s, stroke);
            let shoulders = [
                p(3.0, 19.0),
                p(4.0, 15.5),
                p(6.5, 13.8),
                p(9.0, 13.5),
                p(11.5, 13.8),
                p(14.0, 15.5),
                p(15.0, 19.0),
            ];
            painter.add(egui::Shape::line(shoulders.to_vec(), stroke));
            let second = [p(16.0, 6.0), p(17.8, 8.0), p(16.0, 10.5)];
            painter.add(egui::Shape::line(second.to_vec(), stroke));
            let second_s = [p(17.5, 14.0), p(19.8, 15.8), p(20.5, 19.0)];
            painter.add(egui::Shape::line(second_s.to_vec(), stroke));
        }
        Icon::Lock => {
            painter.rect_stroke(
                Rect::from_min_max(p(5.0, 11.0), p(19.0, 21.0)),
                CornerRadius::same((2.0 * s).round() as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            let shackle = [
                p(8.0, 11.0),
                p(8.0, 8.0),
                p(10.0, 5.0),
                p(14.0, 5.0),
                p(16.0, 8.0),
                p(16.0, 11.0),
            ];
            painter.add(egui::Shape::line(shackle.to_vec(), stroke));
        }
        Icon::Check => {
            let check_stroke = Stroke::new((2.2 * s).max(1.5), color);
            painter.line_segment([p(5.0, 12.5), p(9.5, 17.0)], check_stroke);
            painter.line_segment([p(9.5, 17.0), p(19.0, 7.5)], check_stroke);
        }
        Icon::Sun => {
            painter.circle_stroke(p(12.0, 12.0), 4.0 * s, stroke);
            for (x1, y1, x2, y2) in [
                (12.0, 2.5, 12.0, 5.0),
                (12.0, 19.0, 12.0, 21.5),
                (2.5, 12.0, 5.0, 12.0),
                (19.0, 12.0, 21.5, 12.0),
                (5.2, 5.2, 7.0, 7.0),
                (17.0, 17.0, 18.8, 18.8),
                (18.8, 5.2, 17.0, 7.0),
                (7.0, 17.0, 5.2, 18.8),
            ] {
                painter.line_segment([p(x1, y1), p(x2, y2)], stroke);
            }
        }
        Icon::Edit => {
            let pts = [
                p(4.0, 20.0),
                p(8.0, 20.0),
                p(19.0, 9.0),
                p(15.0, 5.0),
                p(4.0, 16.0),
                p(4.0, 20.0),
            ];
            painter.add(egui::Shape::line(pts.to_vec(), stroke));
        }
        Icon::Trash => {
            painter.line_segment([p(5.0, 7.0), p(19.0, 7.0)], stroke);
            let top = [p(10.0, 7.0), p(10.0, 4.0), p(14.0, 4.0), p(14.0, 7.0)];
            painter.add(egui::Shape::line(top.to_vec(), stroke));
            let body = [p(7.0, 7.0), p(8.0, 20.0), p(16.0, 20.0), p(17.0, 7.0)];
            painter.add(egui::Shape::line(body.to_vec(), stroke));
        }
        Icon::Close => {
            painter.line_segment([p(6.0, 6.0), p(18.0, 18.0)], stroke);
            painter.line_segment([p(18.0, 6.0), p(6.0, 18.0)], stroke);
        }
        Icon::Clock => {
            painter.circle_stroke(p(12.0, 12.0), 8.5 * s, stroke);
            let hand = [p(12.0, 7.0), p(12.0, 12.0), p(15.0, 14.0)];
            painter.add(egui::Shape::line(hand.to_vec(), stroke));
        }
        Icon::Location => {
            let pin = [
                p(12.0, 21.0),
                p(7.0, 15.0),
                p(5.5, 10.5),
                p(7.5, 5.8),
                p(12.0, 4.0),
                p(16.5, 5.8),
                p(18.5, 10.5),
                p(17.0, 15.0),
                p(12.0, 21.0),
            ];
            painter.add(egui::Shape::line(pin.to_vec(), stroke));
            painter.circle_stroke(p(12.0, 10.0), 2.5 * s, stroke);
        }
        Icon::Repeat => {
            let top = [p(4.0, 11.0), p(6.0, 7.0), p(18.0, 7.0), p(15.5, 4.5)];
            painter.add(egui::Shape::line(top.to_vec(), stroke));
            painter.line_segment([p(18.0, 7.0), p(15.5, 9.5)], stroke);
            let bot = [p(20.0, 13.0), p(18.0, 17.0), p(6.0, 17.0), p(8.5, 19.5)];
            painter.add(egui::Shape::line(bot.to_vec(), stroke));
            painter.line_segment([p(6.0, 17.0), p(8.5, 14.5)], stroke);
        }
        Icon::AlignLeft => {
            painter.line_segment([p(4.0, 7.0), p(20.0, 7.0)], stroke);
            painter.line_segment([p(4.0, 12.0), p(20.0, 12.0)], stroke);
            painter.line_segment([p(4.0, 17.0), p(14.0, 17.0)], stroke);
        }
        Icon::Globe => {
            painter.circle_stroke(p(12.0, 12.0), 8.5 * s, stroke);
            painter.line_segment([p(3.5, 12.0), p(20.5, 12.0)], stroke);
            painter.line_segment([p(12.0, 3.5), p(12.0, 20.5)], stroke);
        }
    }
}

/// Draw a VietSoft `.hbtn` icon button (recommended 44×44 tap target, `r-sm` 8px hover fill).
pub fn icon_button(
    ui: &mut egui::Ui,
    size: f32,
    icon: Icon,
    color: Color32,
    hover_bg: Color32,
    tooltip: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), egui::Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, ds::RADIUS_SM, hover_bg);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            ds::RADIUS_SM,
            Stroke::new(2.5, ui.visuals().selection.stroke.color),
            egui::StrokeKind::Outside,
        );
    }
    let icon_px = (size * 0.46).clamp(15.0, 20.0);
    let icon_rect = Rect::from_center_size(rect.center(), vec2(icon_px, icon_px));
    paint_icon(ui.painter(), icon_rect, icon, color);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tooltip));
    response.on_hover_text(tooltip)
}
